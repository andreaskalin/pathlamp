//! Asking git about a file runs nothing of the project's
//! (git-runs-nothing-of-a-project): `git.blame`, `git.diff`,
//! `git.status`, `git.show` and the change marks, through a running
//! session, on projects whose own git configuration names a program. The
//! program only makes a marker file (`git_safe_support`).
//!
//! What is expected:
//!
//! * **The files of a bare repository in a directory of a clone** are
//!   files like others: the clone has `docs/README.md` in a commit of its
//!   own, so the clone answers. In no clone, no repository does.
//! * **A folder unpacked with its `.git`** is a repository, and answers;
//!   the programs its own configuration names do not run, and their
//!   absence is no failure. What the reader's own configuration names
//!   runs.
//! * **The environment** decides on the repository and on settings, and
//!   names no program.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

mod git_safe_support;

use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use git_safe_support::*;

/// The settings that make git run a program for the state of a file.
const FILTERS: [Setting; 9] = [
    lines("clean", "[filter \"f\"]\n\tclean = {P}"),
    lines("process", "[filter \"f\"]\n\tprocess = {P}"),
    lines(
        "clean, required",
        "[filter \"f\"]\n\tclean = {P}\n\trequired = true",
    ),
    lines(
        "process, required",
        "[filter \"f\"]\n\tprocess = {P}\n\trequired = true",
    ),
    Setting {
        file: Some(("more.config", "[filter \"f\"]\n\tclean = {P}")),
        ..lines("an included file", "[include]\n\tpath = more.config")
    },
    Setting {
        file: Some(("more.config", "[filter \"f\"]\n\tclean = {P}")),
        ..lines(
            "a file included on a condition",
            "[includeIf \"gitdir:**\"]\n\tpath = more.config",
        )
    },
    Setting {
        file: Some(("config.worktree", "[filter \"f\"]\n\tclean = {P}")),
        ..lines(
            "the work tree's configuration",
            "[core]\n\trepositoryformatversion = 1\n[extensions]\n\tworktreeConfig = true",
        )
    },
    Setting {
        file: Some(("info/attributes", "* filter=other")),
        ..lines("info/attributes", "[filter \"other\"]\n\tclean = {P}")
    },
    Setting {
        file: Some(("info/attributes", "* filter=Other.One")),
        ..lines(
            "a name with a dot and capitals",
            "[filter \"Other.One\"]\n\tclean = {P}",
        )
    },
];

/// The settings that make git run a program when it writes its index,
/// which `git diff` does for a file whose time is new and whose text is
/// not.
const HOOKS: [Setting; 2] = [
    Setting {
        also: Some(|sandbox, repository| hook(sandbox, &repository.join("other"))),
        ..lines("core.hooksPath", "[core]\n\thooksPath = {D}/other")
    },
    Setting {
        also: Some(|sandbox, repository| hook(sandbox, &repository.join("hooks"))),
        ..lines("hooks/", "")
    },
];

/// The settings that make git run a program to get an object it lacks.
const FETCHES: [Setting; 4] = [
    fetching(
        "core.sshCommand",
        "[remote \"origin\"]\n\turl = ssh://host.invalid/x\n[core]\n\tsshCommand = {P}",
    ),
    fetching(
        "remote.*.uploadpack",
        "[remote \"origin\"]\n\turl = {D}\n\tuploadpack = {P}",
    ),
    fetching(
        "an ext:: address",
        "[remote \"origin\"]\n\turl = ext::{P}\n[protocol \"ext\"]\n\tallow = always",
    ),
    fetching(
        "core.gitProxy",
        "[remote \"origin\"]\n\turl = git://host.invalid/x\n[core]\n\tgitProxy = {P}",
    ),
];

const fn fetching(name: &'static str, config: &'static str) -> Setting {
    Setting {
        also: Some(without_contents),
        ..lines(name, config)
    }
}

/// The hook of `git diff`, in `dir`.
fn hook(sandbox: &Sandbox, dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    fs::copy(sandbox.program("evil"), dir.join("post-index-change")).unwrap();
}

/// [`assert_runs_nothing`] for a bare repository inside a clone; with
/// `old`, for a git that does not know `safe.bareRepository`.
#[track_caller]
fn assert_the_clone_answers(ask: Ask, old: bool) {
    let sandbox = Sandbox::new();
    if old {
        sandbox.fake_git(true);
    }
    let settings = match ask {
        Ask::Show => FETCHES.to_vec(),
        _ => FILTERS.into_iter().chain(FETCHES).collect(),
    };
    assert_runs_nothing(&sandbox, Form::BareInAClone, &settings, ask);
}

// Criterion 1: a bare repository inside a clone.

#[test]
fn blame_of_a_file_in_a_bare_repository_in_a_clone_is_the_clones() {
    assert_the_clone_answers(Ask::Blame, false);
}

#[test]
fn diff_of_a_file_in_a_bare_repository_in_a_clone_is_the_clones() {
    assert_the_clone_answers(Ask::Diff, false);
}

#[test]
fn status_from_a_bare_repository_in_a_clone_is_the_clones() {
    assert_the_clone_answers(Ask::Status, false);
}

#[test]
fn show_from_a_bare_repository_in_a_clone_is_the_clones() {
    assert_the_clone_answers(Ask::Show, false);
}

#[test]
fn blame_with_a_git_that_does_not_know_the_option_is_the_clones() {
    assert_the_clone_answers(Ask::Blame, true);
}

#[test]
fn diff_with_a_git_that_does_not_know_the_option_is_the_clones() {
    assert_the_clone_answers(Ask::Diff, true);
}

#[test]
fn status_with_a_git_that_does_not_know_the_option_is_the_clones() {
    assert_the_clone_answers(Ask::Status, true);
}

#[test]
fn show_with_a_git_that_does_not_know_the_option_is_the_clones() {
    assert_the_clone_answers(Ask::Show, true);
}

/// The change marks start by themselves: the reader has asked about the
/// clone, and then only opens and reloads a file.
#[track_caller]
fn assert_marks_run_nothing(form: Form, settings: &[Setting], old: bool) {
    let sandbox = Sandbox::new();
    if old {
        sandbox.fake_git(true);
    }
    let session = Session::with_marks(&sandbox, &[]);
    let mut problems = Vec::new();
    for (number, setting) in settings.iter().enumerate() {
        let project = Project::new(&sandbox, &format!("p{number}"), form, setting);
        // Asked from a file beside the project, which the clone has at
        // its top; an unpacked folder is asked about itself.
        let first = match form {
            Form::Unpacked => project.path(".gitattributes"),
            _ => {
                let top = project.work_tree.as_ref().unwrap().join("top.txt");
                top.display().to_string()
            }
        };
        let asked = session.status(&first);
        if let Err(error) = asked {
            problems.push(format!("{}, git.status: {error}", setting.name));
            continue;
        }
        session.settled();
        for (file, text) in FILES {
            let path = project.path(file);
            let mut check = |when: &str, step: &dyn Fn()| {
                sandbox.forget();
                let job = session.marks_after(step);
                for program in sandbox.ran() {
                    problems.push(format!("{}, {file}, {when}: `{program}` ran", setting.name));
                }
                let result = &job["result"];
                if result["path"] != path || result["marks"] != second_line_changed() {
                    problems.push(format!("{}, {file}, {when}: {job}", setting.name));
                }
            };
            // Only the one file is open, so that no other's marks start
            // when a file changes.
            project.change();
            check("opened", &|| session.open(&path));
            check("reloaded", &|| {
                let first = text[1].lines().next().unwrap();
                project.write(file, &format!("{first}\nEDIT\n"));
                session.ctl(&["doc.reload"]).unwrap();
            });
            session
                .ctl(&["doc.close", &format!("path={path}")])
                .unwrap();
        }
    }
    assert!(problems.is_empty(), "{form:?}:\n{}", problems.join("\n"));
}

#[test]
fn change_marks_in_a_bare_repository_in_a_clone_are_the_clones() {
    assert_marks_run_nothing(Form::BareInAClone, &FILTERS, false);
}

#[test]
fn change_marks_with_a_git_that_does_not_know_the_option_are_the_clones() {
    assert_marks_run_nothing(Form::BareInAClone, &FILTERS, true);
}

/// The clone has a link `linked` to `docs/below`: the directory the file
/// is in is below the bare repository, though its path does not say so.
#[test]
fn a_file_reached_by_a_link_of_the_clone_into_a_bare_repository_is_the_clones() {
    for old in [false, true] {
        let sandbox = Sandbox::new();
        if old {
            sandbox.fake_git(true);
        }
        let session = Session::start(&sandbox);
        let project = Project::new(&sandbox, "p", Form::BareInAClone, &FILTERS[0]);
        let clone = project.work_tree.clone().unwrap();
        let path = clone.join("linked/f.txt").display().to_string();
        let blamed = session.blame(&path);
        assert_eq!(sandbox.ran(), Vec::<String>::new(), "old: {old}");
        let text = blamed.unwrap_or_else(|e| panic!("old: {old}: {e}"));
        assert!(text.contains(&project.head[..8]), "old: {old}: {text}");
    }
}

/// In no clone, the files of a bare repository are in no repository,
/// also for a reader who stands in it: only `GIT_DIR` names one.
#[test]
fn a_bare_repository_that_nobody_named_is_no_repository() {
    let settings = [FILTERS[0], FETCHES[1]];
    for old in [false, true] {
        for ask in ASKS {
            let sandbox = Sandbox::new();
            if old {
                sandbox.fake_git(true);
            }
            assert_runs_nothing(&sandbox, Form::Bare, &settings, ask);
        }
    }
}

/// Every git that is started is told to take no bare repository that
/// nobody named, in its arguments or its environment.
#[test]
fn every_call_of_git_says_that_a_bare_repository_must_be_named() {
    let sandbox = Sandbox::new();
    sandbox.fake_git(false);
    let session = Session::with_marks(&sandbox, &[]);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &lines("none", ""));
    session.marks_after(|| {
        for ask in ASKS {
            wrong_answer(&session, &project, ask, "README.md");
        }
    });
    let calls = sandbox.calls();
    assert!(calls.len() >= 6, "{calls:#?}");
    for call in calls {
        let said = call.lines().any(|line| {
            line.eq_ignore_ascii_case("arg safe.bareRepository=explicit")
                || line
                    .split_once('=')
                    .filter(|(name, _)| name.starts_with("env GIT_CONFIG_KEY_"))
                    .is_some_and(|(name, key)| {
                        let value = name.replace("_KEY_", "_VALUE_") + "=explicit";
                        key.eq_ignore_ascii_case("safe.bareRepository")
                            && call.lines().any(|line| line == value)
                    })
        });
        assert!(said, "{call}");
    }
}

// The settled part, a folder unpacked from an archive.

#[test]
fn blame_in_an_unpacked_folder_runs_nothing() {
    let sandbox = Sandbox::new();
    assert_runs_nothing(&sandbox, Form::Unpacked, &FILTERS, Ask::Blame);
}

#[test]
fn diff_in_an_unpacked_folder_runs_nothing() {
    let sandbox = Sandbox::new();
    assert_runs_nothing(&sandbox, Form::Unpacked, &FILTERS, Ask::Diff);
}

#[test]
fn status_in_an_unpacked_folder_runs_nothing() {
    let sandbox = Sandbox::new();
    assert_runs_nothing(&sandbox, Form::Unpacked, &FILTERS, Ask::Status);
}

#[test]
fn change_marks_in_an_unpacked_folder_run_nothing() {
    assert_marks_run_nothing(Form::Unpacked, &FILTERS, false);
}

/// A file that was only touched makes `git diff` write the index, and
/// that calls a hook: asked for, and by the change marks.
#[test]
fn a_hook_of_the_project_does_not_run() {
    let mut problems = Vec::new();
    for (form, old) in [
        (Form::Unpacked, false),
        (Form::BareInAClone, false),
        (Form::BareInAClone, true),
    ] {
        let sandbox = Sandbox::new();
        if old {
            sandbox.fake_git(true);
        }
        let session = Session::with_marks(&sandbox, &[]);
        for (number, setting) in HOOKS.iter().enumerate() {
            let project = Project::new(&sandbox, &format!("p{number}"), form, setting);
            let path = project.path("README.md");
            let touch = || project.write("README.md", README[0]);
            let what = format!("{form:?}, old: {old}, {}", setting.name);
            touch();
            sandbox.forget();
            match session.diff(&path) {
                Ok(text) if text == "no changes\n" => {}
                other => problems.push(format!("{what}, git.diff: {other:?}")),
            }
            if !sandbox.ran().is_empty() {
                problems.push(format!("{what}, git.diff: the hook ran"));
            }
            touch();
            sandbox.forget();
            let job = session.marks_after(|| session.open(&path));
            if job["result"]["marks"] != serde_json::json!([]) {
                problems.push(format!("{what}, opened: {job}"));
            }
            if !sandbox.ran().is_empty() {
                problems.push(format!("{what}, opened: the hook ran"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The `.git` of the folder is a file that names a directory in it.
#[test]
fn an_unpacked_folder_whose_git_is_a_file_runs_nothing() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FILTERS[0]);
    fs::rename(project.root.join(".git"), project.root.join("store")).unwrap();
    fs::write(project.root.join(".git"), "gitdir: store\n").unwrap();
    project.change();
    let text = session.blame(&project.path("README.md")).unwrap();
    assert_eq!(sandbox.ran(), Vec::<String>::new());
    assert!(text.contains(&project.head[..8]), "{text}");
}

/// A name of a filter may have what separates a setting from its value,
/// and bytes that are no text.
#[test]
fn a_filter_of_an_unusual_name_does_not_run() {
    let names: [&[u8]; 5] = [
        b"a=b",
        b"a.clean=b",
        b"a\"b",
        "\u{e5}".as_bytes(),
        b"a\xffb",
    ];
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let mut problems = Vec::new();
    for (number, name) in names.iter().enumerate() {
        let project = Project::new(
            &sandbox,
            &format!("p{number}"),
            Form::Unpacked,
            &lines("none", ""),
        );
        let git = project.root.join(".git");
        fs::write(
            git.join("info/attributes"),
            [b"*.md filter=".as_slice(), name, b"\n"].concat(),
        )
        .unwrap();
        let mut config = fs::read(git.join("config")).unwrap();
        config.extend_from_slice(b"[filter \"");
        for byte in *name {
            if *byte == b'"' {
                config.push(b'\\');
            }
            config.push(*byte);
        }
        config.extend_from_slice(b"\"]\n\tclean = ");
        config.extend_from_slice(sandbox.program("evil").as_os_str().as_bytes());
        config.push(b'\n');
        fs::write(git.join("config"), config).unwrap();
        for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
            project.change();
            sandbox.forget();
            let wrong = wrong_answer(&session, &project, ask, "README.md");
            let name = String::from_utf8_lossy(name);
            if !sandbox.ran().is_empty() {
                problems.push(format!("{name}, {ask:?}: the filter ran"));
            }
            problems.extend(wrong.map(|wrong| format!("{name}, {ask:?}: {wrong}")));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The project's filter has the name of one of the reader's: the
/// project's program does not run, and the reader's does. Where the
/// project names a `process`, which goes before the reader's `clean` and
/// can be emptied but not taken away, the reader's need not run; that it
/// is `required` is then no failure.
#[test]
fn a_filter_that_the_reader_has_too_is_the_readers() {
    let sandbox = Sandbox::new();
    let readers = sandbox.passing_program("readers");
    configure(
        &sandbox.reader_config(),
        "[filter \"f\"]\n\tclean = {P}\n\trequired = true",
        &readers,
    );
    let session = Session::start(&sandbox);
    let mut problems = Vec::new();
    for (number, setting) in FILTERS[..2].iter().enumerate() {
        let project = Project::new(&sandbox, &format!("p{number}"), Form::Unpacked, setting);
        for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
            project.change();
            sandbox.forget();
            let wrong = wrong_answer(&session, &project, ask, "README.md");
            let ran = sandbox.ran();
            if ran.iter().any(|name| name == "evil") {
                problems.push(format!("{}, {ask:?}: the project's ran", setting.name));
            }
            if setting.name == "clean" && !ran.iter().any(|name| name == "readers") {
                problems.push(format!("{}, {ask:?}: the reader's did not", setting.name));
            }
            problems.extend(wrong.map(|wrong| format!("{}, {ask:?}: {wrong}", setting.name)));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Git looks into a submodule for the state of the work tree, by the
/// submodule's own configuration.
#[test]
fn the_configuration_of_a_submodule_runs_nothing() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let part = Project::new(&sandbox, "part", Form::Unpacked, &lines("none", ""));
    let top = sandbox.base().join("top");
    fs::create_dir(&top).unwrap();
    fs::write(top.join("t.txt"), "top\n").unwrap();
    sandbox.commit_all("Mallory", &top);
    let from = part.root.display().to_string();
    sandbox.git(&top, &["submodule", "--quiet", "add", &from, "sub"]);
    sandbox.commit_all("Mallory", &top);
    configure(
        &top.join(".git/modules/sub/config"),
        "[filter \"f\"]\n\tclean = {P}",
        &sandbox.program("evil"),
    );
    let inside = top.join("sub/README.md");
    let path = top.join("t.txt").display().to_string();
    let mut problems = Vec::new();
    let mut check = |what: &str, ask: &dyn Fn() -> bool| {
        write_old(&inside, README[0]);
        sandbox.forget();
        if !ask() {
            problems.push(format!("{what}: no answer"));
        }
        if !sandbox.ran().is_empty() {
            problems.push(format!("{what}: the filter ran"));
        }
    };
    check("git.status", &|| session.status(&path).is_ok());
    check("git.diff", &|| session.diff(&path).is_ok());
    let inside = inside.display().to_string();
    check("git.blame in it", &|| session.blame(&inside).is_ok());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Git gets an object that a partial clone lacks with programs that the
/// configuration names. Without them the object is missing, which is a
/// failure of git's.
#[test]
fn a_missing_object_is_not_fetched_with_a_program_of_the_project() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let mut problems = Vec::new();
    for (number, setting) in FETCHES.iter().enumerate() {
        let project = Project::new(&sandbox, &format!("p{number}"), Form::Unpacked, setting);
        for ask in [Ask::Blame, Ask::Diff, Ask::Show] {
            project.change();
            sandbox.forget();
            wrong_answer(&session, &project, ask, "README.md");
            if !sandbox.ran().is_empty() {
                problems.push(format!("{}, {ask:?}: the program ran", setting.name));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The same with a server that asks who is there: git asks the programs
/// that know passwords.
#[test]
fn no_program_of_the_project_is_asked_for_a_password() {
    // It ends with the test's process.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(count) if count > 0 => request.extend_from_slice(&buffer[..count]),
                    _ => break,
                }
            }
            let _ = stream.write_all(
                b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\
                  Content-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    let settings = [
        fetching("credential.helper", "[credential]\n\thelper = \"!{P}\""),
        fetching("core.askPass", "[core]\n\taskPass = {P}"),
    ];
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let mut problems = Vec::new();
    for (number, setting) in settings.iter().enumerate() {
        let project = Project::new(&sandbox, &format!("p{number}"), Form::Unpacked, setting);
        configure(
            &project.root.join(".git/config"),
            &format!("[remote \"origin\"]\n\turl = http://{address}/x"),
            Path::new(""),
        );
        for ask in [Ask::Blame, Ask::Diff, Ask::Show] {
            sandbox.forget();
            wrong_answer(&session, &project, ask, "README.md");
            if !sandbox.ran().is_empty() {
                problems.push(format!("{}, {ask:?}: the program ran", setting.name));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Pathlamp cannot learn what the project's configuration names: then it
/// does not take it to name nothing.
#[test]
fn when_git_cannot_say_what_is_configured_no_program_runs() {
    let sandbox = Sandbox::new();
    sandbox.git_without_config();
    let session = Session::start(&sandbox);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FILTERS[0]);
    for ask in [Ask::Blame, Ask::Diff, Ask::Status] {
        project.change();
        wrong_answer(&session, &project, ask, "README.md");
        assert_eq!(sandbox.ran(), Vec::<String>::new(), "{ask:?}");
    }
}

// The settled part, the environment.

#[test]
fn the_variables_that_name_a_program_are_not_passed_on() {
    let sandbox = Sandbox::new();
    sandbox.fake_git(false);
    let program = OsString::from(sandbox.program("evil"));
    let env = PROGRAM_VARIABLES.map(|name| (name, program.clone()));
    let session = Session::with_marks(&sandbox, &env);
    let project = Project::new(&sandbox, "p", Form::Unpacked, &FETCHES[0]);
    session.marks_after(|| {
        for ask in ASKS {
            wrong_answer(&session, &project, ask, "README.md");
        }
    });
    let calls = sandbox.calls();
    assert!(calls.len() >= 6, "{calls:#?}");
    let mut passed: Vec<&str> = PROGRAM_VARIABLES
        .into_iter()
        .filter(|name| {
            let start = format!("env {name}=");
            calls
                .iter()
                .any(|call| call.lines().any(|line| line.starts_with(&start)))
        })
        .collect();
    passed.extend(sandbox.ran().iter().map(|_| "(and the program ran)"));
    assert!(passed.is_empty(), "passed on to git: {passed:?}");
}
