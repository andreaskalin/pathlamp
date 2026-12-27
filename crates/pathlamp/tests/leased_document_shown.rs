//! A document whose lease another program keeps, in a session that is
//! served and in the viewer on a terminal: neither is held by it for
//! longer than three seconds, the reader is told why, and what was shown
//! stays until the file can be read (story leased-document-in-time).
//!
//! A leased file takes the place of an open one by a rename, for which
//! nobody opens it. The holder gives the lease back after [`KEPT`], long
//! before the system does, so that every test ends. Linux only.
#![cfg(target_os = "linux")]

mod common;
#[path = "../../../test-support/lease.rs"]
mod lease;
mod typed_pipes_common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use lease::Lease;
use pathlamp_ptytest::{Harness, Screen};
use serde_json::{Value, json};
use typed_pipes_common::*;

/// How long a lease is kept that is not given back in time.
const KEPT: Duration = Duration::from_secs(6);
/// The session answers this long after it has first asked for the file.
const MOST: Duration = Duration::from_secs(3);
/// How long a holder takes that gives the lease back.
const A_WHILE: Duration = Duration::from_millis(500);

const TEXT: &str = "# Head\n\nas it was\n";
const NEW: &str = "# Head\n\nwhat is new\n\nas it was\n";
const LATER: &str = "# Head\n\nlater still\n";

/// What an error of a file that is leased says.
const WHY: &str = "another program";

/// Puts a file with `text` in the place of `path` in one step, leased
/// until it has been asked back for `after`.
fn exchange_leased(place: &Place, path: &str, text: &str, after: Duration) -> Lease {
    place.write("new", text);
    let new = place.path("new");
    let lease = Lease::given_back(Path::new(&new), after);
    fs::rename(new, path).unwrap();
    lease
}

fn exchange(place: &Place, path: &str, text: &str) {
    place.write("new", text);
    fs::rename(place.path("new"), path).unwrap();
}

/// Since when somebody has asked for the file.
#[track_caller]
fn asked(lease: &Lease) -> Instant {
    until("somebody to open the leased file", || lease.asked_at())
}

/// `attempt` says how long it took and judges what came of it: the
/// fastest of some counts, as a busy machine only adds time.
#[track_caller]
fn in_time(mut attempt: impl FnMut() -> Duration) {
    let mut fastest = Duration::MAX;
    for _ in 0..3 {
        fastest = fastest.min(attempt());
        if fastest <= MOST {
            return;
        }
    }
    panic!("the answer came {fastest:?} after the file was first asked for");
}

/// What a reload that failed must leave as it was.
fn state(server: &Server) -> Vec<Value> {
    ["doc.info", "doc.text", "nav.history", "mark.list"]
        .map(|method| server.result(method, json!({})))
        .into()
}

// A session that is served.

#[test]
fn a_served_session_refuses_a_leased_document_in_time_and_goes_on() {
    in_time(|| {
        let place = Place::new();
        place.write("a.md", TEXT);
        let path = place.path("a.md");
        let server = Server::start(&place);
        server.open(&place.path("other.md"));
        let was = state(&server);
        let lease = Lease::given_back(Path::new(&path), KEPT);
        let error = server.error("doc.open", json!({ "path": path }));
        let took = asked(&lease).elapsed();
        assert_error(&error, 1003, "doc.unreadable");
        assert!(error["message"].as_str().unwrap().contains(WHY), "{error}");
        assert_eq!(state(&server), was);
        drop(lease);
        server.open(&path);
        assert_eq!(server.text(&path), TEXT);
        took
    });
}

/// The watcher asks for the reload. The next change on disk is read, and
/// so is the file when the reader asks after the lease is given back.
#[test]
fn a_change_on_disk_that_is_leased_holds_no_served_session() {
    in_time(|| {
        let place = Place::new();
        place.write("a.md", TEXT);
        let path = place.path("a.md");
        let server = Server::start(&place);
        server.open(&path);
        server.result("nav.update", json!({"line": 3, "col": 4}));
        server.result("mark.set", json!({"name": "m"}));
        let was = state(&server);
        let lease = exchange_leased(&place, &path, NEW, KEPT);
        let since = asked(&lease);
        // Answered when the reload is over.
        let text = server.text(&path);
        let took = since.elapsed();
        assert_eq!(text, TEXT, "after {took:?}");
        assert_eq!(state(&server), was);
        drop(lease);
        server.result("doc.reload", json!({}));
        assert_eq!(server.text(&path), NEW);
        let again = exchange_leased(&place, &path, TEXT, KEPT);
        asked(&again);
        exchange(&place, &path, LATER);
        server.shows(&path, LATER);
        took
    });
}

// The viewer.

#[track_caller]
fn wait_for(harness: &Harness, text: &str) {
    if let Err(error) = harness.wait_for(|screen| screen.contains(text), LIMIT) {
        panic!("{text:?} was never shown: {error}");
    }
}

/// Waits until the reason is shown, for a little longer than the lease
/// is kept; the time since the file was first asked for.
#[track_caller]
fn told(harness: &Harness, lease: &Lease) -> Duration {
    let since = asked(lease);
    if let Err(error) = harness.wait_for(|screen| screen.contains(WHY), KEPT + MOST) {
        panic!("{WHY:?} was never shown: {error}");
    }
    since.elapsed()
}

/// Keys are answered: the `:` prompt opens, shows what is typed, and
/// closes.
#[track_caller]
fn answers_keys(harness: &Harness) {
    harness.send_keys(":").unwrap();
    harness.send_keys("typed").unwrap();
    wait_for(harness, ":typed");
    harness.send_keys("\x1b").unwrap();
    // The key that follows would else be read with the escape.
    if let Err(error) = harness.wait_for(|screen| !screen.contains(":typed"), LIMIT) {
        panic!("the prompt stayed: {error}");
    }
}

#[track_caller]
fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(LIMIT).unwrap().exit_code(), 0);
}

#[test]
fn the_viewer_says_why_a_change_on_disk_is_not_shown_and_goes_on() {
    in_time(|| {
        let place = Place::new();
        place.write("a.md", TEXT);
        let path = place.path("a.md");
        let harness = place.view("exec $V --session t1 a.md");
        wait_for(&harness, "as it was");
        let lease = exchange_leased(&place, &path, NEW, KEPT);
        let took = told(&harness, &lease);
        let shown = harness.screen();
        assert!(shown.contains("as it was"), "{:?}", shown.rows());
        assert!(!shown.contains("what is new"), "{:?}", shown.rows());
        answers_keys(&harness);
        drop(lease);
        exchange(&place, &path, LATER);
        wait_for(&harness, "later still");
        quit(&harness);
        took
    });
}

#[test]
fn the_viewer_says_why_the_readers_own_reload_shows_nothing_new() {
    in_time(|| {
        let place = Place::new();
        place.write("a.md", TEXT);
        let harness = place.view("exec $V --session t1 a.md");
        wait_for(&harness, "as it was");
        let path = place.path("a.md");
        let lease = Lease::given_back(Path::new(&path), KEPT);
        harness.send_keys(":").unwrap();
        harness.send_keys("doc.reload").unwrap();
        wait_for(&harness, ":doc.reload");
        harness.send_keys("\r").unwrap();
        let took = told(&harness, &lease);
        wait_for(&harness, "as it was");
        answers_keys(&harness);
        quit(&harness);
        took
    });
}

/// From the first of several files on the command line to the second, by
/// the list that is behind it.
#[test]
fn the_viewer_stays_where_it_is_when_another_file_of_the_command_line_is_leased() {
    in_time(|| {
        let place = Place::new();
        place.write("a.md", TEXT);
        let path = place.path("a.md");
        let harness = place.view("exec $V --session t1 other.md a.md");
        wait_for(&harness, "beside");
        harness.send_keys("H").unwrap();
        wait_for(&harness, "results:args");
        let lease = Lease::given_back(Path::new(&path), KEPT);
        harness.send_keys("\t").unwrap();
        harness.send_keys("\t").unwrap();
        harness.send_keys("\r").unwrap();
        let took = told(&harness, &lease);
        wait_for(&harness, "results:args");
        answers_keys(&harness);
        drop(lease);
        harness.send_keys("\r").unwrap();
        wait_for(&harness, "as it was");
        quit(&harness);
        took
    });
}

/// As for a file that cannot be read for another reason, the viewer does
/// not start.
#[test]
fn a_viewer_for_a_leased_file_ends_in_time_with_the_reason() {
    for files in ["a.md", "a.md other.md"] {
        in_time(|| {
            let place = Place::new();
            place.write("a.md", TEXT);
            let path = place.path("a.md");
            let lease = Lease::given_back(Path::new(&path), KEPT);
            let harness = place.view(&format!("exec $V --session t1 {files}"));
            let took = told(&harness, &lease);
            assert_eq!(harness.wait_exit(LIMIT).unwrap().exit_code(), 1, "{files}");
            took
        });
    }
}

#[test]
fn guard_a_change_whose_lease_is_given_back_is_shown_without_a_word_of_it() {
    let place = Place::new();
    place.write("a.md", TEXT);
    let path = place.path("a.md");
    let harness = place.view("exec $V --session t1 a.md");
    wait_for(&harness, "as it was");
    let lease = exchange_leased(&place, &path, NEW, A_WHILE);
    let seen = |screen: &Screen| screen.contains(WHY) || screen.contains("what is new");
    harness.wait_for(seen, LIMIT).unwrap();
    lease.assert_was_asked_back();
    let shown = harness.screen();
    assert!(shown.contains("what is new"), "{:?}", shown.rows());
    assert!(!shown.contains(WHY), "{:?}", shown.rows());
    quit(&harness);
}

/// The refusal that the test of a leased file is held to.
#[test]
fn guard_a_viewer_for_a_file_without_permission_ends_with_the_reason() {
    for files in ["a.md", "a.md other.md"] {
        let place = Place::new();
        place.write("a.md", TEXT);
        let path = place.path("a.md");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&path).is_ok() {
            // Running with the right to read anything: nothing to test.
            return;
        }
        let harness = place.view(&format!("exec $V --session t1 {files}"));
        wait_for(&harness, "Permission denied");
        assert_eq!(harness.wait_exit(LIMIT).unwrap().exit_code(), 1, "{files}");
    }
}
