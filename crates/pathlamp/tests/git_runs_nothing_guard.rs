//! What stays as it is when asking git runs nothing of a project's
//! (git-runs-nothing-of-a-project): the repositories a reader has, however
//! their `.git` looks, the reader's own configuration and environment,
//! and the settings of a project that never ran.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

mod git_safe_support;

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use git_safe_support::*;

const PLAIN: Setting = lines("none", "");

/// The settings that name a program which no call of pathlamp has run.
const IDLE: [Setting; 6] = [
    lines("smudge", "[filter \"f\"]\n\tsmudge = {P}"),
    lines("core.fsmonitor", "[core]\n\tfsmonitor = {P}"),
    lines(
        "external diff and textconv",
        "[diff]\n\texternal = {P}\n[diff \"f\"]\n\tcommand = {P}\n\ttextconv = {P}",
    ),
    lines(
        "pager and editor",
        "[core]\n\tpager = {P}\n\teditor = {P}\n[pager]\n\tstatus = {P}\n\tshow = {P}\n\
         \tdiff = {P}\n\tblame = {P}",
    ),
    Setting {
        also: Some(signed),
        ..lines(
            "gpg",
            "[gpg]\n\tprogram = {P}\n[gpg \"openpgp\"]\n\tprogram = {P}\n\
             [log]\n\tshowSignature = true",
        )
    },
    lines(
        "aliases",
        "[alias]\n\tstatus = !{P}\n\tshow = !{P}\n\tdiff = !{P}\n\tblame = !{P}\n\tconfig = !{P}",
    ),
];

/// Gives the commit `HEAD` of `repository` a signature, which git would
/// ask a program about.
fn signed(sandbox: &Sandbox, repository: &Path) {
    let dir = format!("--git-dir={}", repository.display());
    let git = |args: &[&str]| {
        let mut all = vec![dir.as_str()];
        all.extend(args);
        sandbox.git_as("Mallory", sandbox.base(), &all)
    };
    let commit = git(&["cat-file", "commit", "HEAD"]);
    let signature = "gpgsig -----BEGIN PGP SIGNATURE-----\n \n x\n -----END PGP SIGNATURE-----";
    let commit = commit.replacen("\n\n", &format!("\n{signature}\n\n"), 1);
    let file = repository.join("signed");
    fs::write(&file, commit + "\n").unwrap();
    let file = file.display().to_string();
    let id = git(&["hash-object", "-t", "commit", "-w", &file]);
    git(&["update-ref", "HEAD", &id]);
}

#[test]
fn the_settings_that_never_ran_do_not_run() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let mut problems = Vec::new();
    for (number, setting) in IDLE.iter().enumerate() {
        let mut project = Project::new(&sandbox, &format!("p{number}"), Form::Unpacked, setting);
        project.head = sandbox.git(&project.root, &["rev-parse", "HEAD"]);
        for ask in ASKS {
            project.change();
            sandbox.forget();
            let wrong = wrong_answer(&session, &project, ask, "README.md");
            if !sandbox.ran().is_empty() {
                problems.push(format!("{}, {ask:?}: the program ran", setting.name));
            }
            problems.extend(wrong.map(|wrong| format!("{}, {ask:?}: {wrong}", setting.name)));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Panics unless the repository of `project` answers every command about
/// both of its files.
#[track_caller]
fn assert_answers(session: &Session<'_>, project: &Project, what: &str) {
    for ask in ASKS {
        for (file, _) in FILES {
            project.change();
            let wrong = wrong_answer(session, project, ask, file);
            assert_eq!(wrong, None, "{what}, {ask:?}, {file}");
        }
    }
}

/// The project at `root`, which the work tree `root` answers for.
fn project_at(root: PathBuf, head: String) -> Project {
    Project {
        work_tree: Some(root.clone()),
        root,
        own_head: head.clone(),
        head,
    }
}

#[test]
fn every_kind_of_dot_git_of_the_readers_answers() {
    for old in [false, true] {
        let sandbox = Sandbox::new();
        if old {
            sandbox.fake_git(true);
        }
        let session = Session::start(&sandbox);
        let base = sandbox.base();
        let main = Project::new(&sandbox, "main", Form::Unpacked, &PLAIN);
        let head = main.head.clone();
        let from = main.root.display().to_string();
        assert_answers(&session, &main, "a directory");

        sandbox.git(&main.root, &["worktree", "add", "-q", "../worktree"]);
        let worktree = project_at(base.join("worktree"), head.clone());
        assert!(worktree.root.join(".git").is_file());
        assert_answers(&session, &worktree, "a worktree");

        let top = base.join("top");
        fs::create_dir(&top).unwrap();
        fs::write(top.join("t.txt"), "top\n").unwrap();
        sandbox.commit_all("Alice", &top);
        sandbox.git(&top, &["submodule", "--quiet", "add", &from, "sub"]);
        let submodule = project_at(top.join("sub"), head.clone());
        assert!(submodule.root.join(".git").is_file());
        assert_answers(&session, &submodule, "a submodule");

        sandbox.git(&top, &["clone", "-q", &from, "inner"]);
        let inner = project_at(top.join("inner"), head.clone());
        assert_answers(&session, &inner, "a clone inside another repository");

        sandbox.git(base, &["clone", "-q", &from, "linked"]);
        let linked = project_at(base.join("linked"), head.clone());
        fs::rename(linked.root.join(".git"), base.join("store")).unwrap();
        symlink("../store", linked.root.join(".git")).unwrap();
        assert_answers(&session, &linked, "a link");

        fs::remove_file(linked.root.join(".git")).unwrap();
        fs::write(linked.root.join(".git"), "gitdir: ../store\n").unwrap();
        assert_answers(&session, &linked, "a file");
    }
}

/// A submodule at another commit than the repository has is a change.
#[test]
fn a_submodule_at_another_commit_is_listed() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let part = Project::new(&sandbox, "part", Form::Unpacked, &PLAIN);
    let top = sandbox.base().join("top");
    fs::create_dir(&top).unwrap();
    fs::write(top.join("t.txt"), "top\n").unwrap();
    sandbox.commit_all("Alice", &top);
    let from = part.root.display().to_string();
    sandbox.git(&top, &["submodule", "--quiet", "add", &from, "sub"]);
    sandbox.commit_all("Alice", &top);
    let path = top.join("t.txt").display().to_string();
    assert_eq!(session.status(&path).unwrap(), Vec::<String>::new());
    let args = ["commit", "-q", "--allow-empty", "-m", "More"];
    sandbox.git(&top.join("sub"), &args);
    let sub = format!("modified {}", top.join("sub").display());
    assert_eq!(session.status(&path).unwrap(), [sub]);
}

/// The file's directory is a link of the reader's into a repository.
#[test]
fn a_file_in_a_linked_directory_is_blamed() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &PLAIN);
    let link = sandbox.base().join("elsewhere/link");
    symlink(project.root.join("below"), &link).unwrap();
    let path = link.join("f.txt").display().to_string();
    let text = session.blame(&path).unwrap();
    assert!(text.contains(&project.head[..8]), "{text}");
}

#[test]
fn a_directory_in_no_repository_is_in_none() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let file = sandbox.base().join("elsewhere/a.txt");
    fs::write(&file, "a\n").unwrap();
    let path = file.display().to_string();
    let errors = [
        session.blame(&path).unwrap_err(),
        session.diff(&path).unwrap_err(),
        session.status(&path).unwrap_err(),
        session.show(&path, "HEAD").unwrap_err(),
    ];
    for error in errors {
        assert!(no_repository(&error), "{error}");
    }
}

/// `GIT_DIR` and `GIT_WORK_TREE` name the repository, wherever the file
/// is; the work tree has no `.git`.
#[test]
fn git_dir_and_git_work_tree_name_the_repository() {
    let sandbox = Sandbox::new();
    let project = Project::new(&sandbox, "p", Form::Unpacked, &PLAIN);
    let store = sandbox.base().join("store");
    fs::rename(project.root.join(".git"), &store).unwrap();
    let env = [
        ("GIT_DIR", store.into_os_string()),
        ("GIT_WORK_TREE", project.root.clone().into_os_string()),
    ];
    let session = Session::start_with(&sandbox, &env);
    let path = project.path("README.md");
    let text = session.blame(&path).unwrap();
    assert!(text.contains(&project.head[..8]), "{text}");
    let entries = FILES.map(|(file, _)| format!("modified {}", project.path(file)));
    assert_eq!(session.status(&path).unwrap(), entries);
    let shown = session.show(&path, &project.head).unwrap();
    assert!(shown.contains(&project.head), "{shown}");
}

/// A bare repository that the reader names is one, from anywhere.
#[test]
fn a_bare_repository_that_git_dir_names_shows_its_commits() {
    let sandbox = Sandbox::new();
    let project = Project::new(&sandbox, "p", Form::Unpacked, &PLAIN);
    let from = project.root.display().to_string();
    sandbox.git(
        sandbox.base(),
        &["clone", "-q", "--bare", &from, "bare.git"],
    );
    let file = sandbox.base().join("elsewhere/a.txt");
    fs::write(&file, "a\n").unwrap();
    let named = sandbox.base().join("bare.git").into_os_string();
    let session = Session::start_with(&sandbox, &[("GIT_DIR", named)]);
    let shown = session
        .show(&file.display().to_string(), &project.head)
        .unwrap();
    assert!(shown.contains(&project.head), "{shown}");
}

/// Git refuses the repository of another user, and to name it in
/// pathlamp's own call must not take that away. (The variable is git's
/// own, for its tests.)
#[test]
fn a_repository_of_another_user_is_still_refused() {
    let sandbox = Sandbox::new();
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FILTER);
    let env = [("GIT_TEST_ASSUME_DIFFERENT_OWNER", OsString::from("1"))];
    let session = Session::start_with(&sandbox, &env);
    let path = project.path("README.md");
    let errors = [
        session.blame(&path).unwrap_err(),
        session.diff(&path).unwrap_err(),
        session.status(&path).unwrap_err(),
        session.show(&path, &project.head).unwrap_err(),
    ];
    for error in errors {
        let text = error.to_string();
        assert!(text.contains("dubious ownership"), "{error}");
    }
    assert_eq!(sandbox.ran(), Vec::<String>::new());
}

const FILTER: Setting = lines("clean", "[filter \"f\"]\n\tclean = {P}");

/// What the reader's own configuration names runs, as Git LFS does: from
/// the global file, the system's, and the environment.
#[test]
fn a_filter_of_the_readers_own_runs() {
    let sandbox = Sandbox::new();
    let project = Project::new(&sandbox, "p", Form::Unpacked, &PLAIN);
    let readers = sandbox.passing_program("readers");
    let program = readers.clone().into_os_string();
    let file = sandbox.base().join("some.gitconfig");
    configure(
        &file,
        "[filter \"f\"]\n\tclean = {P}\n\trequired = true",
        &readers,
    );
    let file = file.into_os_string();
    let parameter = format!("'filter.f.clean={}'", readers.display());
    let places: [(&str, Vec<(&str, OsString)>); 4] = [
        ("global", vec![("GIT_CONFIG_GLOBAL", file.clone())]),
        ("system", vec![("GIT_CONFIG_SYSTEM", file)]),
        (
            "GIT_CONFIG_COUNT",
            vec![
                ("GIT_CONFIG_COUNT", "1".into()),
                ("GIT_CONFIG_KEY_0", "filter.f.clean".into()),
                ("GIT_CONFIG_VALUE_0", program),
            ],
        ),
        (
            "GIT_CONFIG_PARAMETERS",
            vec![("GIT_CONFIG_PARAMETERS", parameter.into())],
        ),
    ];
    for (place, env) in places {
        let session = Session::start_with(&sandbox, &env);
        for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
            project.change();
            sandbox.forget();
            let wrong = wrong_answer(&session, &project, ask, "README.md");
            assert_eq!(wrong, None, "{place}, {ask:?}");
            assert_eq!(sandbox.ran(), ["readers"], "{place}, {ask:?}");
        }
        drop(session);
        // The next session has the same name.
        let _ = fs::remove_file(sandbox.base().join("run/pathlamp/t1.sock"));
    }
}
