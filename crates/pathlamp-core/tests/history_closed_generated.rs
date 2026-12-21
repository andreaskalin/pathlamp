//! `doc.close` of a document with no file or directory to open again
//! (the help, a results list, what a git command made, standard input)
//! removes its entries from the history (P103, `docs/decisions.md`),
//! whether it was current or not; a closed directory keeps its entries,
//! and going to one lists the directory again.
//!
//! The files are `f0.txt` .. `f2.txt` of sixty lines in a temporary
//! directory.

#![cfg(unix)]

mod git_support;

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use git_support::BlameFixture;
use pathlamp_core::Session;
use serde_json::{Value, json};

const LINES: usize = 60;

struct Files {
    _dir: tempfile::TempDir,
    root: String,
    paths: Vec<String>,
}

fn files() -> Files {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-closed-generated-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let text: String = (1..=LINES).map(|n| format!("row {n}\n")).collect();
    let paths = (0..3)
        .map(|n| {
            let path = root.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect();
    Files {
        _dir: dir,
        root: root.to_string_lossy().into_owned(),
        paths,
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn place(location: &Value) -> (String, u64) {
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn shown(session: &mut Session) -> (String, u64) {
    let location = call(session, "session.info", json!({}))["location"].clone();
    place(&location)
}

/// The entries of `nav.history` as (path, line), and the index (0 when
/// the history is empty).
fn history(session: &mut Session) -> (Vec<(String, u64)>, Option<u64>) {
    let list = call(session, "nav.history", json!({}));
    let entries = list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| place(&e["location"]))
        .collect();
    (entries, list["index"].as_u64())
}

fn at(path: &str, line: u64) -> (String, u64) {
    (path.to_owned(), line)
}

fn goto(session: &mut Session, path: &str, line: u64) {
    call(session, "nav.goto", json!({"path": path, "line": line}));
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn close(session: &mut Session, path: &str) {
    call(session, "doc.close", json!({ "path": path }));
}

/// Opens a document with no file behind it, as a jump, and returns its
/// path.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Help,
    Results,
    Git,
}

fn make(session: &mut Session, kind: Kind, files: &Files, git: &BlameFixture) -> String {
    match kind {
        Kind::Help => {
            call(session, "help.open", json!({}));
        }
        Kind::Results => {
            call(
                session,
                "search.filter_lines",
                json!({"path": files.paths[1], "pattern": "row"}),
            );
        }
        Kind::Git => {
            let handle = call(
                session,
                "git.blame",
                json!({"path": git.repo.path("src/main.rs")}),
            );
            let job = handle["job"].as_str().unwrap().to_owned();
            session
                .wait_job(&job, Some(Duration::from_secs(20)))
                .unwrap();
        }
    }
    session.current_document().unwrap().path.clone()
}

/// The place `f0:1`, then `f1:5`, then the document made, closed while
/// current, then a jump to `f2:9`: the history has no entry for it and
/// Back goes step by step to `f0` with no error.
fn check_closed_while_current(
    session: &mut Session,
    files: &Files,
    made: impl FnOnce(&mut Session) -> String,
) {
    open(session, &files.paths[0]);
    goto(session, &files.paths[1], 5);
    let before = history(session);
    assert_eq!(before.0.len(), 2);

    let id = made(session);
    assert!(
        history(session).0.iter().any(|e| e.0 == id),
        "{id} is listed"
    );
    close(session, &id);

    let (listed, index) = history(session);
    assert_eq!(listed, before.0, "no entry for {id}");
    assert_eq!(index, Some(1), "the entry before it is current");

    let left = shown(session);
    assert_eq!(left, at(&files.paths[1], 5), "the place before is shown");
    goto(session, &files.paths[2], 9);
    let expected = [at(&files.paths[0], 1), left.clone(), at(&files.paths[2], 9)];
    assert_eq!(history(session), (expected.to_vec(), Some(2)));

    let back = call(session, "nav.back", json!({}));
    assert_eq!(place(&back), left);
    assert_eq!(shown(session), left);
    let back = call(session, "nav.back", json!({}));
    assert_eq!(place(&back), at(&files.paths[0], 1));
    assert_eq!(shown(session), at(&files.paths[0], 1));
    assert!(
        session.dispatch("nav.back", json!({})).is_err(),
        "the first"
    );
    call(session, "nav.forward", json!({}));
    let forward = call(session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(&files.paths[2], 9));
    assert_eq!(history(session).0.len(), 3);
}

#[test]
fn the_help_closed_while_current_leaves_the_history() {
    let files = files();
    let git = BlameFixture::new("closed-help");
    let mut session = Session::new();
    check_closed_while_current(&mut session, &files, |s| make(s, Kind::Help, &files, &git));
}

#[test]
fn closing_a_generated_document_returns_to_the_cursor_and_view_it_was_opened_from() {
    each_kind(|kind, files, git| {
        let mut session = Session::new();
        open(&mut session, &files.paths[0]);
        goto(&mut session, &files.paths[1], 5);
        call(
            &mut session,
            "nav.update",
            json!({"line": 45, "col": 3, "top_line": 40}),
        );
        let left = call(&mut session, "session.info", json!({}))["location"].clone();
        let id = make(&mut session, kind, files, git);

        close(&mut session, &id);

        let now = call(&mut session, "session.info", json!({}))["location"].clone();
        assert_eq!(now, left, "{kind:?}");
        call(&mut session, "nav.back", json!({}));
        assert_eq!(shown(&mut session), at(&files.paths[0], 1), "{kind:?}");
        call(&mut session, "nav.forward", json!({}));
        let again = call(&mut session, "session.info", json!({}))["location"].clone();
        assert_eq!(again, left, "{kind:?}: the place is still in the history");
    });
}

/// The entry before is in a file closed meanwhile: the document then
/// shown is another one, at its start, and the entry is kept.
#[test]
fn closing_a_generated_document_opened_from_a_file_closed_since_keeps_its_entry() {
    each_kind(|kind, files, git| {
        let mut session = Session::new();
        open(&mut session, &files.paths[0]);
        goto(&mut session, &files.paths[1], 5);
        let id = make(&mut session, kind, files, git);
        close(&mut session, &files.paths[1]);

        close(&mut session, &id);

        assert_eq!(shown(&mut session), at(&files.paths[0], 1), "{kind:?}");
        let entries = [at(&files.paths[0], 1), at(&files.paths[1], 5)];
        assert_eq!(
            history(&mut session),
            (entries.to_vec(), Some(1)),
            "{kind:?}"
        );
    });
}

#[test]
fn a_results_list_closed_while_current_leaves_the_history() {
    let files = files();
    let git = BlameFixture::new("closed-results");
    let mut session = Session::new();
    check_closed_while_current(&mut session, &files, |s| {
        make(s, Kind::Results, &files, &git)
    });
}

#[test]
fn a_git_document_closed_while_current_leaves_the_history() {
    let files = files();
    let git = BlameFixture::new("closed-git");
    let mut session = Session::new();
    check_closed_while_current(&mut session, &files, |s| make(s, Kind::Git, &files, &git));
}

/// Runs the test `name` again in a process whose standard input is
/// `stdin`, which stays open (the producer has not finished) until the
/// child ends; the child fails the test by exiting at once, or is killed
/// after `limit`, so the test fails in bounded time. `CHILD` is set in
/// the child, which runs `body`.
fn with_open_stdin(name: &str, stdin: &str, limit: Duration, body: impl FnOnce()) {
    if std::env::var_os("PATHLAMP_TEST_STDIN_CHILD").is_some() {
        return body();
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("PATHLAMP_TEST_STDIN_CHILD", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(stdin.as_bytes()).unwrap();
    pipe.flush().unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if started.elapsed() > limit {
            child.kill().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let output = child.wait_with_output().unwrap();
    drop(pipe);
    let report = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let status = status.unwrap_or_else(|| panic!("hung for {limit:?}\n{report}"));
    assert!(status.success(), "{report}");
}

#[test]
fn standard_input_closed_while_current_leaves_the_history() {
    with_open_stdin(
        "standard_input_closed_while_current_leaves_the_history",
        "one\ntwo\nthree\n",
        Duration::from_secs(30),
        || {
            let files = files();
            let mut session = Session::new();
            // Else `doc.open` reads standard input to its end.
            session.set_change_poster(|_| {});
            check_closed_while_current(&mut session, &files, |s| {
                open(s, "-");
                "-".to_owned()
            });
        },
    );
}

#[test]
fn closed_standard_input_still_open_at_the_producer_is_never_read_again_by_back() {
    with_open_stdin(
        "closed_standard_input_still_open_at_the_producer_is_never_read_again_by_back",
        "one\ntwo\nthree\n",
        Duration::from_secs(30),
        || {
            let files = files();
            let mut session = Session::new();
            session.set_change_poster(|_| {});
            open(&mut session, &files.paths[0]);
            goto(&mut session, &files.paths[1], 5);
            open(&mut session, "-");
            close(&mut session, "-");
            goto(&mut session, &files.paths[2], 9);

            let back = call(&mut session, "nav.back", json!({}));
            assert_eq!(place(&back).0, files.paths[1]);
            let back = call(&mut session, "nav.back", json!({}));
            assert_eq!(place(&back), at(&files.paths[0], 1));
            assert!(
                history(&mut session).0.iter().all(|e| e.0 != "-"),
                "no entry for standard input"
            );
            assert!(
                session.current_document().unwrap().path != "-",
                "standard input was not opened again"
            );
        },
    );
}

/// `f0`, `f1:5`, the document made, `f2:9`: the document is closed while
/// it is not current, with entries on both sides.
fn closed_aside(session: &mut Session, files: &Files, kind: Kind, git: &BlameFixture) -> String {
    open(session, &files.paths[0]);
    goto(session, &files.paths[1], 5);
    let id = make(session, kind, files, git);
    goto(session, &files.paths[2], 9);
    assert_eq!(history(session).0.len(), 4);
    id
}

fn each_kind(check: impl Fn(Kind, &Files, &BlameFixture)) {
    let files = files();
    let git = BlameFixture::new("closed-aside");
    for kind in [Kind::Help, Kind::Results, Kind::Git] {
        check(kind, &files, &git);
    }
}

#[test]
fn closed_while_not_current_the_history_stays_at_the_same_entry() {
    each_kind(|kind, files, git| {
        let mut session = Session::new();
        let id = closed_aside(&mut session, files, kind, git);

        close(&mut session, &id);

        let (listed, index) = history(&mut session);
        assert_eq!(
            listed,
            [
                at(&files.paths[0], 1),
                at(&files.paths[1], 5),
                at(&files.paths[2], 9)
            ],
            "{kind:?}"
        );
        assert_eq!(index, Some(2), "{kind:?}: still at the f2 entry");
        assert_eq!(shown(&mut session), at(&files.paths[2], 9));
        call(&mut session, "nav.back", json!({}));
        assert_eq!(shown(&mut session), at(&files.paths[1], 5), "{kind:?}");
        call(&mut session, "nav.back", json!({}));
        assert_eq!(shown(&mut session), at(&files.paths[0], 1), "{kind:?}");
        call(&mut session, "nav.forward", json!({"count": 2}));
        assert_eq!(shown(&mut session), at(&files.paths[2], 9), "{kind:?}");
    });
}

#[test]
fn closed_while_not_current_with_the_history_before_it_the_position_stays() {
    each_kind(|kind, files, git| {
        let mut session = Session::new();
        let id = closed_aside(&mut session, files, kind, git);
        call(&mut session, "nav.back", json!({"count": 2}));
        assert_eq!(shown(&mut session).0, files.paths[1]);

        close(&mut session, &id);

        let (listed, index) = history(&mut session);
        assert_eq!(listed.len(), 3, "{kind:?}");
        assert_eq!(index, Some(1), "{kind:?}: still at the f1 entry");
        call(&mut session, "nav.forward", json!({}));
        assert_eq!(shown(&mut session), at(&files.paths[2], 9), "{kind:?}");
        call(&mut session, "nav.back", json!({"count": 2}));
        assert_eq!(shown(&mut session).0, files.paths[0], "{kind:?}");
    });
}

#[test]
fn neighbours_left_at_the_same_place_are_one_entry() {
    each_kind(|kind, files, git| {
        let mut session = Session::new();
        open(&mut session, &files.paths[0]);
        goto(&mut session, &files.paths[1], 5);
        let id = make(&mut session, kind, files, git);
        goto(&mut session, &files.paths[1], 5);
        assert_eq!(history(&mut session).0.len(), 4, "{kind:?}");

        close(&mut session, &id);

        let (listed, index) = history(&mut session);
        assert_eq!(
            listed,
            [at(&files.paths[0], 1), at(&files.paths[1], 5)],
            "{kind:?}"
        );
        assert_eq!(index, Some(1), "{kind:?}");
        call(&mut session, "nav.back", json!({}));
        assert_eq!(shown(&mut session), at(&files.paths[0], 1), "{kind:?}");
        assert!(session.dispatch("nav.back", json!({})).is_err());
    });
}

#[test]
fn the_first_entry_removed_leaves_the_rest() {
    each_kind(|kind, files, git| {
        let mut session = Session::new();
        let id = make(&mut session, kind, files, git);
        open(&mut session, &files.paths[0]);
        goto(&mut session, &files.paths[1], 5);
        assert_eq!(history(&mut session).0.len(), 3, "{kind:?}");

        close(&mut session, &id);

        let (listed, index) = history(&mut session);
        assert_eq!(
            listed,
            [at(&files.paths[0], 1), at(&files.paths[1], 5)],
            "{kind:?}"
        );
        assert_eq!(index, Some(1), "{kind:?}");
        call(&mut session, "nav.back", json!({}));
        assert_eq!(shown(&mut session), at(&files.paths[0], 1), "{kind:?}");
        assert!(session.dispatch("nav.back", json!({})).is_err());
    });
}

#[test]
fn the_only_entry_removed_leaves_an_empty_history_that_the_next_jump_starts() {
    each_kind(|kind, files, git| {
        let mut session = Session::new();
        let id = make(&mut session, kind, files, git);
        assert_eq!(history(&mut session).0.len(), 1, "{kind:?}");

        close(&mut session, &id);

        assert_eq!(history(&mut session), (vec![], Some(0)), "{kind:?}");
        assert!(session.dispatch("nav.back", json!({})).is_err());
        goto(&mut session, &files.paths[1], 5);

        let mut fresh = Session::new();
        goto(&mut fresh, &files.paths[1], 5);
        assert_eq!(history(&mut session), history(&mut fresh), "{kind:?}");
        assert_eq!(history(&mut session).1, Some(0));
    });
}

/// `f0`, the directory listed with the cursor on line 3, `f1:5`, then
/// the directory closed: its entry stays.
fn closed_directory(files: &Files) -> Session {
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(&mut session, "dir.open", json!({"path": files.root}));
    call(
        &mut session,
        "nav.update",
        json!({"line": 3, "col": 1, "top_line": 1}),
    );
    goto(&mut session, &files.paths[1], 5);
    close(&mut session, &files.root);
    assert_eq!(history(&mut session).0.len(), 3);
    session
}

fn assert_listed_again(session: &mut Session, files: &Files, context: &str) {
    assert_eq!(shown(session), at(&files.root, 3), "{context}");
    let info = call(session, "doc.info", json!({}));
    assert_eq!(info["kind"], "directory", "{context}: {info}");
    assert_eq!(info["path"], files.root, "{context}");
}

#[test]
fn back_to_the_entry_of_a_closed_directory_lists_it_again_at_its_line() {
    let files = files();
    let mut session = closed_directory(&files);
    call(&mut session, "nav.back", json!({}));
    assert_listed_again(&mut session, &files, "nav.back");
}

#[test]
fn forward_to_the_entry_of_a_closed_directory_lists_it_again_at_its_line() {
    let files = files();
    let mut session = closed_directory(&files);
    call(&mut session, "nav.back", json!({"count": 2}));
    assert_eq!(shown(&mut session).0, files.paths[0]);
    call(&mut session, "nav.forward", json!({}));
    assert_listed_again(&mut session, &files, "nav.forward");
}

#[test]
fn jump_to_the_entry_of_a_closed_directory_lists_it_again_at_its_line() {
    let files = files();
    let mut session = closed_directory(&files);
    call(&mut session, "nav.jump", json!({"index": 1}));
    assert_listed_again(&mut session, &files, "nav.jump");
}
