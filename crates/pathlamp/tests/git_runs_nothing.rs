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
