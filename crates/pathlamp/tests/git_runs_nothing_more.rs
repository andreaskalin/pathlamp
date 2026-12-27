//! More ways in which a project's own configuration could reach a
//! program or a file when pathlamp asks git about it, beside those of
//! `git_runs_nothing.rs`: through a submodule's diff, through a program of
//! the reader's that asks git what is configured, through what is not a
//! file; and what pathlamp does when it cannot learn, or cannot say, what
//! is to hold.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

mod git_safe_support;

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use git_safe_support::*;

const FILTER: Setting = lines("clean", "[filter \"f\"]\n\tclean = {P}");

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The real `git`: call it before the sandbox has one of its own.
fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|candidate| candidate.is_file())
        .unwrap()
}

/// With `diff.submodule = diff` git starts itself in a submodule for the
/// text of its change, and that git goes by the submodule's own
/// configuration.
#[test]
fn the_text_of_a_submodules_change_is_not_asked_for() {
    for whose in ["the project's", "the reader's"] {
        let sandbox = Sandbox::new();
        let part = Project::new(&sandbox, "part", Form::Unpacked, &lines("none", ""));
        let top = sandbox.base().join("top");
        fs::create_dir(&top).unwrap();
        fs::write(top.join("t.txt"), "top\n").unwrap();
        let from = part.root.display().to_string();
        sandbox.commit_all("Mallory", &top);
        sandbox.git(&top, &["submodule", "--quiet", "add", &from, "sub"]);
        sandbox.commit_all("Mallory", &top);
        let sub = top.join("sub");
        fs::write(sub.join("README.md"), README[1]).unwrap();
        sandbox.commit_all("Mallory", &sub);
        let head = sandbox.commit_all("Mallory", &top);
        let evil = sandbox.program("evil");
        configure(
            &top.join(".git/modules/sub/config"),
            "[diff]\n\texternal = {P}\n[diff \"f\"]\n\tcommand = {P}",
            &evil,
        );
        let config = match whose {
            "the project's" => top.join(".git/config"),
            _ => sandbox.reader_config(),
        };
        configure(&config, "[diff]\n\tsubmodule = diff", Path::new(""));
        let session = Session::start(&sandbox);
        let path = top.join("t.txt").display().to_string();
        let shown = session.show(&path, &head).unwrap();
        assert!(shown.contains("+Subproject commit"), "{whose}: {shown}");
        assert_eq!(sandbox.ran(), Vec::<String>::new(), "{whose}");
    }
}

/// A chain of files, and conditions that ask what else is configured.
#[test]
fn a_program_of_a_file_that_is_included_in_any_way_does_not_run() {
    let settings = [
        Setting {
            file: Some(("one.config", "[include]\n\tpath = two.config")),
            also: Some(|sandbox, repository| {
                let two = repository.join("two.config");
                configure(&two, FILTER.config, &sandbox.program("evil"));
            }),
            ..lines("a chain", "[include]\n\tpath = one.config")
        },
        Setting {
            file: Some(("more.config", FILTER.config)),
            ..lines(
                "on a branch",
                "[includeIf \"onbranch:main\"]\n\tpath = more.config",
            )
        },
        Setting {
            file: Some(("more.config", FILTER.config)),
            ..lines(
                "on an address",
                "[remote \"x\"]\n\turl = https://host.invalid/x\n\
                 [includeIf \"hasconfig:remote.*.url:https://**\"]\n\tpath = more.config",
            )
        },
    ];
    for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
        assert_runs_nothing(&Sandbox::new(), Form::Unpacked, &settings, ask);
    }
}

/// `GIT_CONFIG` names the file that `git config` lists in the place of
/// all others, and no other call of git goes by it.
#[test]
fn a_variable_that_hides_the_configuration_hides_no_program() {
    let sandbox = Sandbox::new();
    let empty = sandbox.base().join("empty.gitconfig");
    fs::write(&empty, "").unwrap();
    let session = Session::start_with(&sandbox, &[("GIT_CONFIG", empty.into_os_string())]);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FILTER);
    for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
        project.change();
        let wrong = wrong_answer(&session, &project, ask, "README.md");
        assert_eq!(wrong, None, "{ask:?}");
        assert_eq!(sandbox.ran(), Vec::<String>::new(), "{ask:?}");
    }
}

/// A filter of the reader's may ask git for settings of its own, as Git
/// LFS does for the programs of its extensions.
#[test]
fn a_program_of_the_readers_is_not_told_a_program_of_the_projects() {
    let sandbox = Sandbox::new();
    let readers = sandbox.passing_program("readers");
    let marker = sandbox.base().join("ran/readers");
    executable(
        &readers,
        &format!(
            "#!/bin/sh\n: > '{}'\n$(git config lfs.extension.x.clean)\nexec cat\n",
            marker.display()
        ),
    );
    configure(&sandbox.reader_config(), FILTER.config, &readers);
    let session = Session::start(&sandbox);
    let setting = lines("lfs", "[lfs \"extension.x\"]\n\tclean = {P}");
    let project = Project::new(&sandbox, "p", Form::Unpacked, &setting);
    for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
        project.change();
        sandbox.forget();
        let wrong = wrong_answer(&session, &project, ask, "README.md");
        assert_eq!(wrong, None, "{ask:?}");
        assert_eq!(sandbox.ran(), ["readers"], "{ask:?}");
    }
}

/// A git before 2.31 takes no settings from numbered variables: it would
/// not hear what pathlamp puts in the place of the project's.
#[test]
fn a_git_that_cannot_be_told_is_not_run_on_a_project_with_a_program() {
    let sandbox = Sandbox::new();
    let real = real_git();
    executable(
        &sandbox.base().join("bin/git"),
        &format!(
            "#!/bin/sh\nunset GIT_CONFIG_COUNT\nexec '{}' \"$@\"\n",
            real.display()
        ),
    );
    let session = Session::start(&sandbox);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FILTER);
    for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
        project.change();
        let wrong = wrong_answer(&session, &project, ask, "README.md");
        assert_eq!(sandbox.ran(), Vec::<String>::new(), "{ask:?}");
        assert!(wrong.is_some_and(|wrong| wrong.contains("2.31")), "{ask:?}");
    }
    // With nothing to put in its place, it answers.
    let plain = Project::new(&sandbox, "q", Form::Unpacked, &lines("none", ""));
    for ask in ASKS {
        plain.change();
        assert_eq!(wrong_answer(&session, &plain, ask, "README.md"), None);
    }
}

/// Nobody writes into the pipe, so that a git that opens it waits.
#[test]
fn a_file_that_is_named_and_is_a_pipe_is_not_opened() {
    let settings = [
        ("core.excludesFile", "[core]\n\texcludesFile = .git/pipe"),
        ("core.attributesFile", "[core]\n\tattributesFile = {D}/pipe"),
        ("diff.orderFile", "[diff]\n\torderFile = .git/pipe"),
        (
            "blame.ignoreRevsFile",
            "[blame]\n\tignoreRevsFile = .git/pipe",
        ),
    ];
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    for (number, (name, config)) in settings.into_iter().enumerate() {
        let setting = lines(name, config);
        let project = Project::new(&sandbox, &format!("p{number}"), Form::Unpacked, &setting);
        let pipe = project.root.join(".git/pipe");
        let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        // Lets a git that waits go on, so that the test ends.
        let (done, ended) = mpsc::channel::<()>();
        let helper = std::thread::spawn(move || {
            let mut waited = false;
            while ended.recv_timeout(Duration::from_secs(5)) == Err(mpsc::RecvTimeoutError::Timeout)
            {
                waited = true;
                // Both ends, which waits for nobody; closed at once.
                let _ = fs::OpenOptions::new().read(true).write(true).open(&pipe);
            }
            waited
        });
        let wrong = ASKS.map(|ask| {
            project.change();
            wrong_answer(&session, &project, ask, "README.md")
        });
        drop(done);
        assert!(!helper.join().unwrap(), "{name}: git waited for the pipe");
        assert_eq!(wrong, [None, None, None, None], "{name}");
    }
}

/// Git writes what it does to a file that a setting names, and takes that
/// setting from no repository.
#[test]
fn a_project_names_no_file_to_write_to() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let setting = lines(
        "trace2",
        "[trace2]\n\tnormalTarget = {D}/written\n\teventTarget = {D}/written\n\
         \tperfTarget = {D}/written",
    );
    let project = Project::new(&sandbox, "p", Form::Unpacked, &setting);
    for ask in ASKS {
        project.change();
        assert_eq!(wrong_answer(&session, &project, ask, "README.md"), None);
    }
    assert!(!project.root.join(".git/written").exists());
}

/// A directory `.git` that is no repository is passed over, as git does.
#[test]
fn a_dot_git_that_is_no_repository_is_passed_over() {
    for old in [false, true] {
        let sandbox = Sandbox::new();
        if old {
            sandbox.fake_git(true);
        }
        let session = Session::start(&sandbox);
        let project = Project::new(&sandbox, "p", Form::Unpacked, &lines("none", ""));
        fs::create_dir(project.root.join("below/.git")).unwrap();
        let text = session.blame(&project.path("below/f.txt")).unwrap();
        assert!(text.contains(&project.head[..8]), "old: {old}: {text}");
    }
}

/// A `.git` file that names what is no repository is git's error, also
/// inside another repository.
#[test]
fn a_dot_git_file_that_names_no_repository_is_an_error() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &lines("none", ""));
    fs::write(project.root.join("below/.git"), "gitdir: nowhere\n").unwrap();
    let error = session.blame(&project.path("below/f.txt")).unwrap_err();
    // A newer git says it in words of its own.
    let of_the_file = error["data"]["stderr"]
        .as_str()
        .is_some_and(|said| said.contains("gitfile does not point to a valid repository"));
    assert!(no_repository(&error) || of_the_file, "{error}");
}

/// Beside its work trees a repository may have none itself: its commits
/// are shown, and it has no state of files.
#[test]
fn a_repository_that_says_it_is_bare_has_no_work_tree() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let project = Project::new(
        &sandbox,
        "p",
        Form::Unpacked,
        &lines("bare", "[core]\n\tbare = true"),
    );
    let path = project.path("README.md");
    let shown = session.show(&path, &project.head).unwrap();
    assert!(shown.contains(&project.head), "{shown}");
    let error = session.status(&path).unwrap_err();
    assert!(error.to_string().contains("work tree"), "{error}");
}

/// `core.worktree` may name a directory above, as some keep the files of
/// their home directory.
#[test]
fn a_work_tree_above_the_repository_answers() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let setting = lines("above", "[core]\n\tworktree = ../..");
    let project = Project::new(&sandbox, "p", Form::Unpacked, &setting);
    let entries = session.status(&project.path("README.md")).unwrap();
    // Seen from there, the files of the commit are gone.
    let gone = entries.iter().filter(|entry| entry.starts_with("deleted"));
    assert!(gone.count() >= 2, "{entries:?}");
}

/// The reader's `GIT_CONFIG_COUNT` may be no number: git says so.
#[test]
fn numbered_settings_that_git_refuses_are_refused() {
    let sandbox = Sandbox::new();
    let env = [("GIT_CONFIG_COUNT", OsString::from("many"))];
    let session = Session::start_with(&sandbox, &env);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FILTER);
    let error = session.blame(&project.path("README.md")).unwrap_err();
    assert!(error.to_string().contains("GIT_CONFIG_COUNT"), "{error}");
    assert_eq!(sandbox.ran(), Vec::<String>::new());
}

/// Git takes a count with a space before it, and pathlamp has to put its
/// own settings after the reader's. When it cannot read the count it
/// says so: that git is too old would send the reader the wrong way.
#[test]
fn a_count_of_settings_that_only_git_can_read_is_named_in_the_error() {
    let sandbox = Sandbox::new();
    let env = [
        ("GIT_CONFIG_COUNT", OsString::from(" 1")),
        ("GIT_CONFIG_KEY_0", OsString::from("core.abbrev")),
        ("GIT_CONFIG_VALUE_0", OsString::from("12")),
    ];
    let session = Session::start_with(&sandbox, &env);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FILTER);
    for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
        project.change();
        let wrong = wrong_answer(&session, &project, ask, "README.md");
        assert_eq!(sandbox.ran(), Vec::<String>::new(), "{ask:?}");
        let wrong = wrong.expect("an error");
        assert!(wrong.contains("GIT_CONFIG_COUNT"), "{ask:?}: {wrong}");
        assert!(!wrong.contains("2.31"), "{ask:?}: {wrong}");
    }
}
