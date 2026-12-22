//! The corners of Back and of the marks after a close: a file that has
//! become a link, and `mark.jump` / `nav.goto path=-` to a place whose
//! document was closed (P102, P103 in `docs/decisions.md`).
//!
//! The files are `f0.txt` .. `f3.txt` of sixty lines in a temporary
//! directory, each line naming its file.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use serde_json::{Value, json};

struct Files {
    _dir: tempfile::TempDir,
    root: String,
    paths: Vec<String>,
}

fn files() -> Files {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-closed-corners-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let paths = (0..4)
        .map(|n| {
            let path = root.join(format!("f{n}.txt"));
            let text: String = (1..=60).map(|l| format!("file {n} row {l}\n")).collect();
            std::fs::write(&path, text).unwrap();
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

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn goto(session: &mut Session, path: &str, line: u64) {
    call(session, "nav.goto", json!({"path": path, "line": line}));
}

fn close(session: &mut Session, path: &str) {
    call(session, "doc.close", json!({ "path": path }));
}

fn shown(session: &mut Session) -> (String, u64) {
    let location = call(session, "session.info", json!({}))["location"].clone();
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

#[cfg(unix)]
fn link_to(target: &str, link: &str) {
    std::fs::remove_file(link).unwrap();
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// `f1` is closed and replaced by a link to `f3`; Back to its entry
/// shows `f3`, at the entry's line, and does not panic.
#[cfg(unix)]
#[test]
fn back_to_the_entry_of_a_file_that_became_a_link_shows_the_file_it_leads_to() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[1], 7);
    goto(&mut session, &files.paths[2], 3);
    close(&mut session, &files.paths[1]);
    link_to(&files.paths[3], &files.paths[1]);

    let back = call(&mut session, "nav.back", json!({}));

    assert_eq!(back["pos"]["line"], 7, "{back}");
    assert_eq!(shown(&mut session), (files.paths[3].clone(), 7));
    assert_eq!(session.current_document().unwrap().path, files.paths[3]);
    assert!(
        session
            .current_document()
            .unwrap()
            .text
            .text()
            .contains("file 3 row 7"),
        "the content of the file the link leads to"
    );
}

#[cfg(unix)]
#[test]
fn jumping_to_the_entry_of_a_file_that_became_a_link_shows_the_file_it_leads_to() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[1], 7);
    goto(&mut session, &files.paths[2], 3);
    close(&mut session, &files.paths[1]);
    link_to(&files.paths[3], &files.paths[1]);

    call(&mut session, "nav.jump", json!({"index": 1}));

    assert_eq!(shown(&mut session), (files.paths[3].clone(), 7));
}

/// A directory made the current document by a jump, left by another
/// jump, and closed: `'` is the place in it.
#[test]
fn mark_jump_to_a_closed_directory_lists_it_again() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    open(&mut session, &files.root);
    goto(&mut session, &files.paths[2], 9);
    close(&mut session, &files.root);

    let reached = call(&mut session, "mark.jump", json!({"name": "'"}));

    assert_eq!(reached["path"], files.root.as_str(), "{reached}");
    assert_eq!(shown(&mut session).0, files.root);
    let text = session.current_document().unwrap().text.text().to_owned();
    assert!(text.contains("f1.txt"), "the listing: {text}");
}

/// The help made the current document by a jump, left by another jump,
/// and closed: it cannot be opened again.
#[test]
fn mark_jump_to_the_closed_help_is_an_error_and_nothing_moves() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(&mut session, "help.open", json!({}));
    let help = session.current_document().unwrap().path.clone();
    goto(&mut session, &files.paths[2], 9);
    close(&mut session, &help);
    let before = shown(&mut session);

    let error = session.dispatch("mark.jump", json!({"name": "'"}));

    assert!(error.is_err(), "the help cannot be opened again: {error:?}");
    assert_eq!(shown(&mut session), before);
    assert_ne!(session.current_document().unwrap().path, help);
    call(&mut session, "nav.back", json!({}));
}

/// Runs the test `name` again in a process whose standard input is
/// `stdin`, which stays open (the producer has not finished) until the
/// child ends; the child is killed after `limit`, so the test fails in
/// bounded time. `PATHLAMP_TEST_STDIN_CHILD` is set in the child, which
/// runs `body`.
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

/// Standard input opened (a jump), left by another jump, and closed,
/// while its producer is still open.
fn closed_standard_input(files: &Files) -> Session {
    let mut session = Session::new();
    // Else `doc.open` reads standard input to its end.
    session.set_change_poster(|_| {});
    open(&mut session, &files.paths[0]);
    open(&mut session, "-");
    goto(&mut session, &files.paths[2], 9);
    close(&mut session, "-");
    session
}

#[test]
fn mark_jump_to_closed_standard_input_is_an_error_at_once_and_reads_nothing() {
    with_open_stdin(
        "mark_jump_to_closed_standard_input_is_an_error_at_once_and_reads_nothing",
        "one\ntwo\nthree\n",
        Duration::from_secs(20),
        || {
            let files = files();
            let mut session = closed_standard_input(&files);
            let before = shown(&mut session);

            let error = session.dispatch("mark.jump", json!({"name": "'"}));

            assert!(error.is_err(), "standard input is gone: {error:?}");
            assert_eq!(shown(&mut session), before);
            call(&mut session, "session.info", json!({}));
        },
    );
}

#[test]
fn goto_standard_input_after_it_was_closed_is_an_error_and_the_session_goes_on() {
    with_open_stdin(
        "goto_standard_input_after_it_was_closed_is_an_error_and_the_session_goes_on",
        "one\ntwo\nthree\n",
        Duration::from_secs(20),
        || {
            let files = files();
            let mut session = closed_standard_input(&files);
            let before = shown(&mut session);

            let error = session.dispatch("nav.goto", json!({"path": "-"}));

            assert!(error.is_err(), "standard input is gone: {error:?}");
            assert_eq!(shown(&mut session), before);
            call(&mut session, "session.info", json!({}));
        },
    );
}
