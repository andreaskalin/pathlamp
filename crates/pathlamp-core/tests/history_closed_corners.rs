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

/// The session reads standard input as it arrives, so what has arrived
/// is still there after the close.
fn shows_standard_input_again(session: &mut Session, method: &str, params: Value) {
    let reached = call(session, method, params);

    assert_eq!(reached["path"], "-", "{reached}");
    assert_eq!(shown(session).0, "-");
    let text = session.current_document().unwrap().text.text().to_owned();
    assert_eq!(text, "one\ntwo\nthree\n");
}

#[test]
fn mark_jump_to_closed_standard_input_shows_what_has_arrived_again() {
    with_open_stdin(
        "mark_jump_to_closed_standard_input_shows_what_has_arrived_again",
        "one\ntwo\nthree\n",
        Duration::from_secs(20),
        || {
            let files = files();
            let mut session = closed_standard_input(&files);
            shows_standard_input_again(&mut session, "mark.jump", json!({"name": "'"}));
        },
    );
}

#[test]
fn goto_standard_input_after_it_was_closed_shows_what_has_arrived_again() {
    with_open_stdin(
        "goto_standard_input_after_it_was_closed_shows_what_has_arrived_again",
        "one\ntwo\nthree\n",
        Duration::from_secs(20),
        || {
            let files = files();
            let mut session = closed_standard_input(&files);
            shows_standard_input_again(&mut session, "nav.goto", json!({"path": "-"}));
        },
    );
}

/// The entries of the history of the file `path`, as `nav.history`
/// lists their locations.
fn entries_of(session: &mut Session, path: &str) -> Vec<Value> {
    call(session, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["location"].clone())
        .filter(|location| location["path"] == path)
        .collect()
}

/// Two entries of `f1`, each with its view, at lines 55 and 30; a reload
/// gives them the anchor of their line. `f1` is then closed and replaced
/// by a link to `f3`, which has two lines.
#[cfg(unix)]
fn entries_about_to_move(files: &Files) -> Session {
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    for (line, top_line) in [(30, 20), (55, 40)] {
        goto(&mut session, &files.paths[1], line);
        call(
            &mut session,
            "nav.update",
            json!({"line": line, "top_line": top_line}),
        );
        goto(&mut session, &files.paths[2], line);
    }
    call(&mut session, "doc.reload", json!({"path": files.paths[1]}));
    let entries = entries_of(&mut session, &files.paths[1]);
    assert_eq!(entries.len(), 2);
    for entry in entries {
        assert!(
            entry["anchor"]["snippet"]
                .as_str()
                .is_some_and(|s| s.starts_with("file 1 row ")),
            "the reload gave the entry an anchor: {entry}"
        );
    }
    close(&mut session, &files.paths[1]);
    std::fs::write(&files.paths[3], "new one\nnew two").unwrap();
    link_to(&files.paths[3], &files.paths[1]);
    session
}

/// Every entry that moved to `f3` is a place in `f3`: no anchor taken
/// from `f1`, and a view whose top line `f3` has.
#[cfg(unix)]
fn assert_moved_entries_are_of_the_new_file(session: &mut Session, files: &Files) {
    let moved = entries_of(session, &files.paths[3]);
    assert_eq!(moved.len(), 2, "{moved:?}");
    for entry in moved {
        assert!(
            !entry["anchor"]["snippet"]
                .as_str()
                .is_some_and(|s| s.contains("file 1")),
            "an anchor of the old file: {entry}"
        );
        let top_line = entry["view"]["top_line"].as_u64();
        assert!(
            top_line.is_some_and(|line| (1..=2).contains(&line)),
            "a view within the two lines: {entry}"
        );
    }
}

#[cfg(unix)]
#[test]
fn entries_moved_by_back_have_no_anchor_of_the_old_file_and_a_view_within_the_new_one() {
    let files = files();
    let mut session = entries_about_to_move(&files);

    // Past the entry of `f2` to the newer of the two entries of `f1`.
    let back = call(&mut session, "nav.back", json!({}));

    assert_eq!(back["path"], files.paths[3].as_str(), "{back}");
    assert_moved_entries_are_of_the_new_file(&mut session, &files);
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert!(
        location["view"]["top_line"].as_u64().unwrap() <= 2,
        "the view shown: {location}"
    );
}

#[cfg(unix)]
#[test]
fn entries_moved_by_a_jump_have_no_anchor_of_the_old_file_and_a_view_within_the_new_one() {
    let files = files();
    let mut session = entries_about_to_move(&files);

    let reached = call(&mut session, "nav.jump", json!({"index": 1}));

    assert_eq!(reached["path"], files.paths[3].as_str(), "{reached}");
    assert_moved_entries_are_of_the_new_file(&mut session, &files);
}

/// `mark.jump` to `name`, which points past the end of `f2` since it was
/// closed and became two lines long: the place reached is in the file,
/// and it is the place the history records.
fn jumps_within_the_shorter_file(session: &mut Session, files: &Files, name: &str) {
    let text = "new one\nnew two";
    std::fs::write(&files.paths[2], text).unwrap();

    let reached = call(session, "mark.jump", json!({"name": name}));

    assert_eq!(reached["path"], files.paths[2].as_str(), "{reached}");
    let within = |location: &Value| {
        location["pos"]["line"]
            .as_u64()
            .is_some_and(|line| (1..=2).contains(&line))
            && location["pos"]["offset"]
                .as_u64()
                .is_some_and(|offset| offset <= text.len() as u64)
    };
    assert!(within(&reached), "a place within two lines: {reached}");
    let at = shown(session);
    assert_eq!(at.1, reached["pos"]["line"].as_u64().unwrap());

    call(session, "nav.back", json!({}));
    let entries = entries_of(session, &files.paths[2]);
    assert!(entries.iter().all(within), "the history: {entries:?}");
    call(session, "nav.forward", json!({}));
    assert_eq!(shown(session), at, "forward, to the place reached");
}

#[test]
fn mark_jump_to_a_closed_file_that_became_shorter_goes_to_a_place_within_it() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(
        &mut session,
        "mark.set",
        json!({"name": "A", "path": files.paths[2], "line": 55}),
    );

    jumps_within_the_shorter_file(&mut session, &files, "A");
}

#[test]
fn mark_jump_to_the_previous_place_in_a_file_that_became_shorter_goes_within_it() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[2], 55);
    goto(&mut session, &files.paths[1], 7);
    close(&mut session, &files.paths[2]);

    jumps_within_the_shorter_file(&mut session, &files, "'");
}
