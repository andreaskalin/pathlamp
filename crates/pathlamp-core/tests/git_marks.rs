//! The `git.marks` job (gutter-marks): the change marks of each open
//! file, started by the session's per-turn step, over fixture
//! repositories built with the real `git` (see `git_support`).
//!
//! What every test expects (the story's "Adjusted 2026-12-07" and its
//! corrected criteria):
//!
//! * The job is no command: `job.list` names it `git.marks`, and it
//!   publishes `git.finished`. Its result is `{path, revision, marks}`:
//!   the file's absolute path, the revision of the document it was
//!   asked for, and `marks` as runs `{start, end, kind}`, lines from 1,
//!   `end` included, `kind` `added`, `changed` or `removed`, in line
//!   order (`pathlamp_git::marks`).
//! * It starts at the end of a turn for each open file document
//!   (source, text, markdown or table) whose revision has no job yet, but only
//!   in a work tree where a git command (`git.status`, `git.diff`,
//!   `git.blame`, `git.show`) has succeeded in this session (P90), and
//!   only with the option `git.marks` on. Nothing else runs git: a file
//!   opened in a repository nobody asked about, or outside any, starts
//!   nothing.
//! * Each revision is asked once; a reload asks for the new revision
//!   and cancels a job of the old one that is still running.
//!
//! Every test drives the turns itself: a job starts in the `settle` of
//! a dispatch or a wait, and is collected only by `wait_job` or a
//! `job.*` command.

#![cfg(unix)]

mod git_support;

use std::os::unix::fs::PermissionsExt;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use git_support::{Repo, fresh_dir, git_command};
use pathlamp_command::Event;
use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const COMMAND: &str = "git.marks";

/// `f.txt` as committed: nine lines `l1` .. `l9`.
const COMMITTED: &str = "l1\nl2\nl3\nl4\nl5\nl6\nl7\nl8\nl9\n";

/// `f.txt` in the work tree: `l2` changed to `L2`, `l5` deleted, `new`
/// added after `l8`. Git diffs it as one hunk with three changes.
const CHANGED: &str = "l1\nL2\nl3\nl4\nl6\nl7\nl8\nnew\nl9\n";

/// The marks of [`CHANGED`].
fn changed_marks() -> Value {
    json!([
        {"start": 2, "end": 2, "kind": "changed"},
        {"start": 5, "end": 5, "kind": "removed"},
        {"start": 8, "end": 8, "kind": "added"},
    ])
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn revision(session: &mut Session, path: &str) -> Value {
    call(session, "doc.info", json!({ "path": path }))["revision"].clone()
}

/// A git command that takes no `path` (`git.status`) or one, run to
/// its end; the outcome of its job.
fn git(session: &mut Session, method: &str, params: Value) -> Result<Value, Value> {
    let handle = session
        .dispatch(method, params)
        .map_err(|e| serde_json::to_value(e).unwrap())?;
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    session
        .wait_job(&job, Some(TIMEOUT))
        .map_err(|e| serde_json::to_value(e).unwrap())
}

/// `git.status` from the current document, which must succeed.
fn status(session: &mut Session) {
    git(session, "git.status", json!({})).unwrap_or_else(|e| panic!("git.status: {e}"));
}

/// The `git.marks` jobs of `job.list`, oldest first: (id, state).
fn marks_jobs(session: &mut Session) -> Vec<(String, String)> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == COMMAND)
        .map(|j| {
            (
                j["job"].as_str().unwrap().to_owned(),
                j["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// Waits for every `git.marks` job and returns each one's id and
/// outcome, oldest first: the result, or the error as JSON.
fn finished_marks(session: &mut Session) -> Vec<(String, Result<Value, Value>)> {
    marks_jobs(session)
        .into_iter()
        .map(|(job, _)| {
            let outcome = session
                .wait_job(&job, Some(TIMEOUT))
                .map_err(|e| serde_json::to_value(e).unwrap());
            (job, outcome)
        })
        .collect()
}

/// The results of the finished `git.marks` jobs of the file `path`,
/// oldest first.
fn results_for(session: &mut Session, path: &str) -> Vec<Value> {
    finished_marks(session)
        .into_iter()
        .filter_map(|(_, outcome)| outcome.ok())
        .filter(|result| result["path"] == path)
        .collect()
}

/// The one result for the file `path`, which must be there.
fn result_for(session: &mut Session, path: &str) -> Value {
    let mut results = results_for(session, path);
    let all = finished_marks(session);
    assert_eq!(results.len(), 1, "one job for {path}: {all:?}");
    results.remove(0)
}

/// The paths the finished `git.marks` jobs were for.
fn marked_paths(session: &mut Session) -> Vec<String> {
    let mut paths: Vec<String> = finished_marks(session)
        .into_iter()
        .map(|(job, outcome)| {
            let result = outcome.unwrap_or_else(|e| panic!("{job}: {e}"));
            result["path"].as_str().unwrap().to_owned()
        })
        .collect();
    paths.sort();
    paths
}

/// A repository with `f.txt` ([`COMMITTED`]) and `keep.txt` committed,
/// and `f.txt` changed to [`CHANGED`] in the work tree.
fn changed_repo(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("f.txt", COMMITTED.as_bytes());
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add f");
    repo.write("f.txt", CHANGED.as_bytes());
    repo
}

/// A session where `git.status` has run in `repo`, from `keep.txt`.
fn asked(repo: &Repo) -> Session {
    let mut session = Session::new();
    open(&mut session, &repo.path("keep.txt"));
    status(&mut session);
    session
}

// Criterion 2: after a `git.status` in the repository, opening a file
// with an added, a changed and a removed line starts a `git.marks` job
// whose result has the three marks as runs, and `git.finished` is
// published with it.

#[test]
fn opening_a_changed_file_in_an_asked_repository_starts_a_git_marks_job() {
    let repo = changed_repo("marks-start");
    let mut session = asked(&repo);
    let before = marks_jobs(&mut session).len();
    open(&mut session, &repo.path("f.txt"));
    let after = marks_jobs(&mut session);
    assert_eq!(after.len(), before + 1, "a job for f.txt: {after:?}");
}

#[test]
fn the_job_s_result_is_the_path_the_revision_and_the_three_marks_as_runs() {
    let repo = changed_repo("marks-result");
    let mut session = asked(&repo);
    let file = repo.path("f.txt");
    open(&mut session, &file);
    let result = result_for(&mut session, &file);
    assert_eq!(result["path"], file, "{result}");
    assert_eq!(
        result["revision"],
        revision(&mut session, &file),
        "{result}"
    );
    assert_eq!(result["marks"], changed_marks(), "{result}");
}

#[test]
fn git_finished_is_published_with_the_job_and_its_result() {
    let repo = changed_repo("marks-event");
    let mut session = asked(&repo);
    let events: Receiver<Event> = session.registry().bus().subscribe("git.finished");
    let file = repo.path("f.txt");
    open(&mut session, &file);
    let finished = finished_marks(&mut session);
    let (job, outcome) = finished
        .iter()
        .find(|(_, outcome)| outcome.as_ref().is_ok_and(|r| r["path"] == file))
        .unwrap_or_else(|| panic!("a job for f.txt: {finished:?}"));
    let published: Vec<Value> = events
        .try_iter()
        .map(|e| e.data)
        .filter(|data| data["job"] == job.as_str())
        .collect();
    assert_eq!(published.len(), 1, "{published:?}");
    assert_eq!(published[0]["command"], COMMAND);
    assert_eq!(published[0]["state"], "done");
    assert_eq!(&published[0]["result"], outcome.as_ref().unwrap());
    assert_eq!(published[0]["result"]["marks"], changed_marks());
}

// Criterion 3: no uncommitted change gives a job with no marks; a file
// outside any repository, or in one no git command has run in, or with
// `git.marks = false`, starts no job; a `git.status` then starts one for
// each file of that repository already open.

#[test]
fn a_file_with_no_uncommitted_change_gets_a_job_with_no_marks() {
    let repo = changed_repo("marks-clean");
    let mut session = asked(&repo);
    let keep = repo.path("keep.txt");
    let result = result_for(&mut session, &keep);
    assert_eq!(result["path"], keep, "{result}");
    assert_eq!(result["marks"], json!([]), "{result}");
}

#[test]
fn a_file_outside_any_repository_starts_no_job() {
    let repo = changed_repo("marks-outside");
    let (_dir, outside_dir) = fresh_dir("marks-outside-plain");
    let outside = outside_dir.join("plain.txt");
    std::fs::write(&outside, "plain\n").unwrap();
    let outside = outside.display().to_string();

    let mut session = asked(&repo);
    assert_eq!(
        marked_paths(&mut session),
        [repo.path("keep.txt")],
        "the repository asked has its file marked"
    );
    open(&mut session, &outside);
    // A git command from outside fails, and asks for nothing.
    assert!(git(&mut session, "git.status", json!({})).is_err());
    call(&mut session, "doc.reload", json!({}));
    assert_eq!(marked_paths(&mut session), [repo.path("keep.txt")]);
}

#[test]
fn a_repository_no_git_command_ran_in_gets_no_job_until_git_status_runs_there() {
    let asked_repo = changed_repo("marks-later");
    let mut other = Repo::new("marks-later-other");
    other.write("o.txt", b"o\n");
    other.commit("Add o");
    other.write("o.txt", b"O\n");
    asked_repo.write("doc/notes.md", b"# Notes\n\nSome text.\n");

    let mut session = Session::new();
    open(&mut session, &other.path("o.txt"));
    open(&mut session, &asked_repo.path("f.txt"));
    open(&mut session, &asked_repo.path("doc/notes.md"));
    call(&mut session, "doc.reload", json!({}));
    call(&mut session, "doc.info", json!({}));
    assert_eq!(
        marks_jobs(&mut session),
        [],
        "no git before the reader asks"
    );

    // From `doc/notes.md`: the work tree's root is asked, so every open
    // file under it, and nothing of the other repository.
    status(&mut session);
    let mut expected = vec![asked_repo.path("doc/notes.md"), asked_repo.path("f.txt")];
    expected.sort();
    assert_eq!(marked_paths(&mut session), expected);
    let f = result_for(&mut session, &asked_repo.path("f.txt"));
    assert_eq!(f["marks"], changed_marks(), "{f}");
}

#[test]
fn git_diff_git_blame_and_git_show_each_ask_for_the_repository_s_marks() {
    for (method, params) in [
        ("git.diff", json!({})),
        ("git.blame", json!({})),
        ("git.show", json!({"id": "HEAD"})),
    ] {
        let repo = changed_repo(&format!("marks-ask-{method}"));
        let file = repo.path("f.txt");
        let mut session = Session::new();
        open(&mut session, &file);
        assert_eq!(marks_jobs(&mut session), [], "{method}");
        git(&mut session, method, params).unwrap_or_else(|e| panic!("{method}: {e}"));
        assert_eq!(
            marked_paths(&mut session),
            std::slice::from_ref(&file),
            "{method}"
        );
        let result = result_for(&mut session, &file);
        assert_eq!(result["marks"], changed_marks(), "{method}: {result}");
    }
}

#[test]
fn a_git_command_that_failed_asks_for_nothing() {
    let repo = changed_repo("marks-failed");
    repo.write("untracked.txt", b"new\n");
    let file = repo.path("f.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    let blamed = git(
        &mut session,
        "git.blame",
        json!({"path": repo.path("untracked.txt")}),
    );
    assert!(blamed.is_err(), "{blamed:?}");
    assert_eq!(marks_jobs(&mut session), [], "a failed git.blame");

    call(&mut session, "doc.open", json!({ "path": file }));
    status(&mut session);
    assert_eq!(marked_paths(&mut session), [file]);
}

/// Opens `f.txt` and `keep.txt` of a changed repository in `session`,
/// runs `git.status`, then reloads `f.txt` after a change on disk; the
/// `git.marks` jobs that started.
fn every_way_to_ask(session: &mut Session, name: &str) -> Vec<(String, String)> {
    let repo = changed_repo(name);
    let file = repo.path("f.txt");
    open(session, &file);
    open(session, &repo.path("keep.txt"));
    status(session);
    call(session, "doc.open", json!({ "path": file }));
    repo.write("f.txt", b"l1\n");
    call(session, "doc.reload", json!({ "path": file }));
    let jobs = marks_jobs(session);
    finished_marks(session);
    jobs
}

#[test]
fn with_the_option_off_no_job_starts() {
    let mut on = Session::new();
    assert!(
        !every_way_to_ask(&mut on, "marks-option-on").is_empty(),
        "the option is on by default"
    );

    let mut off = Session::new();
    call(
        &mut off,
        "config.set",
        json!({"name": "git.marks", "value": false}),
    );
    assert_eq!(every_way_to_ask(&mut off, "marks-option-off"), []);
}

#[test]
fn each_revision_is_asked_once() {
    let repo = changed_repo("marks-once");
    let mut session = asked(&repo);
    let file = repo.path("f.txt");
    open(&mut session, &file);
    finished_marks(&mut session);
    let jobs = marks_jobs(&mut session);
    assert_eq!(jobs.len(), 2, "keep.txt and f.txt: {jobs:?}");
    for _ in 0..3 {
        call(&mut session, "doc.info", json!({}));
        call(&mut session, "doc.open", json!({ "path": file }));
        open(&mut session, &repo.path("keep.txt"));
        finished_marks(&mut session);
    }
    assert_eq!(marks_jobs(&mut session), jobs);
}

#[test]
fn a_diff_or_blame_document_gets_no_job() {
    let repo = changed_repo("marks-generated");
    let file = repo.path("f.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    git(&mut session, "git.diff", json!({})).unwrap();
    call(&mut session, "doc.open", json!({ "path": file }));
    git(&mut session, "git.blame", json!({})).unwrap();
    git(&mut session, "git.status", json!({})).unwrap();
    assert_eq!(
        marked_paths(&mut session),
        [file],
        "only the file, not git:diff:, git:blame: or results:"
    );
}

// Criterion 4: a renamed file with one line edited has one mark; an
// untracked file, or any file of a repository with no commit, is all
// added.

/// Ten lines `r1` .. `r10`.
const TEN: &str = "r1\nr2\nr3\nr4\nr5\nr6\nr7\nr8\nr9\nr10\n";

#[test]
fn a_renamed_file_with_one_line_edited_has_one_mark() {
    let mut repo = Repo::new("marks-rename");
    repo.write("old.txt", TEN.as_bytes());
    repo.commit("Add old");
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.write("new.txt", TEN.replace("r4\n", "R4\n").as_bytes());
    let file = repo.path("new.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    status(&mut session);
    let result = result_for(&mut session, &file);
    assert_eq!(
        result["marks"],
        json!([{"start": 4, "end": 4, "kind": "changed"}]),
        "{result}"
    );
}

#[test]
fn an_untracked_file_is_all_added() {
    let mut repo = Repo::new("marks-untracked");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    repo.write("u.txt", b"a\nb\nc\n");
    let file = repo.path("u.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    status(&mut session);
    let result = result_for(&mut session, &file);
    assert_eq!(
        result["marks"],
        json!([{"start": 1, "end": 3, "kind": "added"}]),
        "{result}"
    );
}

#[test]
fn a_file_of_a_repository_with_no_commit_is_all_added() {
    let repo = Repo::new("marks-unborn");
    repo.write("a.txt", b"a\nb\n");
    let file = repo.path("a.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    status(&mut session);
    let result = result_for(&mut session, &file);
    assert_eq!(
        result["marks"],
        json!([{"start": 1, "end": 2, "kind": "added"}]),
        "{result}"
    );
}

// Criterion 5: after an edit on disk and `doc.reload`, a new job for the
// new revision reports the new marks.

/// [`CHANGED`] edited again: back to [`COMMITTED`] but for `l9`.
const EDITED: &str = "l1\nl2\nl3\nl4\nl5\nl6\nl7\nl8\nL9\n";

#[test]
fn a_reload_starts_a_job_for_the_new_revision_with_the_new_marks() {
    let repo = changed_repo("marks-reload");
    let mut session = asked(&repo);
    let file = repo.path("f.txt");
    open(&mut session, &file);
    let first = result_for(&mut session, &file);
    assert_eq!(first["marks"], changed_marks(), "{first}");

    repo.write("f.txt", EDITED.as_bytes());
    let reloaded = call(&mut session, "doc.reload", json!({ "path": file }));
    assert_ne!(reloaded["revision"], first["revision"]);
    let results = results_for(&mut session, &file);
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(results[0], first);
    assert_eq!(results[1]["revision"], reloaded["revision"], "{results:?}");
    assert_eq!(
        results[1]["marks"],
        json!([{"start": 9, "end": 9, "kind": "changed"}]),
        "{results:?}"
    );
}

#[test]
fn a_reload_cancels_the_old_revision_s_job_while_it_runs() {
    let repo = changed_repo("marks-reload-cancel");
    let file = repo.path("f.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    // The job for the first revision starts at the end of the wait, and
    // nothing collects it before the reload.
    status(&mut session);
    repo.write("f.txt", EDITED.as_bytes());
    let reloaded = call(&mut session, "doc.reload", json!({ "path": file }));

    let jobs = marks_jobs(&mut session);
    assert_eq!(jobs.len(), 2, "{jobs:?}");
    assert_eq!(jobs[0].1, "cancelled", "{jobs:?}");
    let results = results_for(&mut session, &file);
    assert_eq!(results.len(), 1, "{results:?}");
    assert_eq!(results[0]["revision"], reloaded["revision"]);
    assert_eq!(
        results[0]["marks"],
        json!([{"start": 9, "end": 9, "kind": "changed"}])
    );
}

// Which files of the open documents are marked: those of the work trees
// asked, of the kinds that have marks.

#[test]
fn a_file_of_a_nested_repository_nothing_asked_about_gets_no_job() {
    let repo = changed_repo("marks-nested");
    let inner = repo.root().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    let in_inner = |args: &[&str]| {
        let status = git_command()
            .current_dir(&inner)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    in_inner(&["init", "-q", "-b", "main", "."]);
    std::fs::write(inner.join("n.txt"), "n\n").unwrap();
    in_inner(&["add", "n.txt"]);
    in_inner(&["commit", "-q", "-m", "Add n"]);
    std::fs::write(inner.join("n.txt"), "N\n").unwrap();

    let mut session = asked(&repo);
    open(&mut session, &repo.path("inner/n.txt"));
    open(&mut session, &repo.path("f.txt"));
    assert_eq!(
        marked_paths(&mut session),
        [repo.path("f.txt"), repo.path("keep.txt")],
        "the file under the asked work tree, in another repository, is not"
    );
}

#[test]
fn a_table_file_gets_marks() {
    let mut repo = Repo::new("marks-table");
    repo.write("keep.txt", b"keep\n");
    repo.write("t.csv", b"a,b\n1,2\n");
    repo.commit("Add table");
    repo.write("t.csv", b"a,b\n1,3\n");
    let mut session = asked(&repo);
    open(&mut session, &repo.path("t.csv"));
    let results = results_for(&mut session, &repo.path("t.csv"));
    assert_eq!(results.len(), 1, "{results:?}");
    assert_eq!(
        results[0]["marks"],
        json!([{"start": 2, "end": 2, "kind": "changed"}])
    );
}

#[test]
fn closing_a_document_cancels_its_running_job() {
    let repo = changed_repo("marks-close");
    let file = repo.path("f.txt");
    let mut session = Session::new();
    // The job waits at a gate, so that it cannot have ended when it is
    // looked at. The gate also opens when its sender is dropped.
    let (_gate, gated) = mpsc::channel::<()>();
    let gated = Mutex::new(gated);
    session.hold_git_marks(move || {
        let _ = gated.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    open(&mut session, &file);
    // The job starts at the end of the wait, and nothing collects it.
    status(&mut session);
    let before = marks_jobs(&mut session);
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0].1, "running", "{before:?}");
    call(&mut session, "doc.close", json!({ "path": file }));
    let after = marks_jobs(&mut session);
    assert_eq!(after.len(), 1, "{after:?}");
    assert_eq!(after[0].1, "cancelled", "{after:?}");
}

#[test]
fn an_empty_untracked_file_has_no_marks() {
    let mut repo = Repo::new("marks-empty");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    repo.write("empty.txt", b"");
    let file = repo.path("empty.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    status(&mut session);
    let result = result_for(&mut session, &file);
    assert_eq!(result["marks"], json!([]), "{result}");
}

// marks-after-reopen: a user's hook on `doc.closed` that opens the same
// file again. The hook is a program, so its `doc.open` runs when its job
// is collected, after the turn of the `doc.close` has forgotten the file:
// the file opened again is asked for anew.

#[test]
fn a_hook_on_doc_closed_that_opens_the_file_again_gets_the_marks_of_its_new_text() {
    let repo = changed_repo("marks-hook-reopen");
    let file = repo.path("f.txt");
    let (_dir, config) = fresh_dir("marks-hook-config");
    let program = config.join("reopen");
    std::fs::write(
        &program,
        format!("#!/bin/sh\necho \"doc.open path='{file}'\"\n"),
    )
    .unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    let toml = config.join("config.toml");
    std::fs::write(
        &toml,
        format!(
            "[hooks.\"doc.closed\"]\nrun = \"{}\"\nstdout = \"commands\"\n",
            program.display()
        ),
    )
    .unwrap();
    let mut session = Session::with_config(
        &[],
        load(ConfigSpec {
            file: Some(toml),
            ..ConfigSpec::default()
        }),
    );
    assert_eq!(session.config_issues(), []);
    open(&mut session, &repo.path("keep.txt"));
    status(&mut session);
    open(&mut session, &file);
    assert_eq!(result_for(&mut session, &file)["marks"], changed_marks());

    repo.write("f.txt", COMMITTED.as_bytes());
    call(&mut session, "doc.close", json!({ "path": file }));
    let hook = call(&mut session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|job| job["command"] == "hook:doc.closed")
        .map(|job| job["job"].as_str().unwrap().to_owned())
        .expect("the hook runs");
    session.wait_job(&hook, Some(TIMEOUT)).unwrap();

    let results = results_for(&mut session, &file);
    assert_eq!(results.last().unwrap()["marks"], json!([]), "{results:?}");
    assert_eq!(results.len(), 2, "{results:?}");
}
