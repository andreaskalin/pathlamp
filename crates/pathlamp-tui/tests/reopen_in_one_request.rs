//! A document closed and opened again in one request shows its new text
//! (release 2, reopen-in-one-request-stale): a changed file, and standard
//! input with more arrived, its stream still open or ended. Both start at
//! revision 1 again, as the document the view holds.

mod one_request_common;

use std::io::Write;
use std::path::Path;
use std::process::{Command as Process, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use one_request_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Viewing};
use serde_json::{Value, json};

fn close_and_open(path: Value) -> [Command; 2] {
    [
        ("doc.close", json!({"path": path})),
        ("doc.open", json!({"path": path})),
    ]
}

#[test]
fn a_changed_file_closed_and_opened_in_one_request_is_shown_as_it_is_now() {
    let mut viewer = Viewer::new(&documents(), "the old text\n");
    viewer.write("the new text\n");
    let [close, open] = close_and_open(path());
    let answers = viewer.run(&[close, open, ("doc.text", json!({}))], &[3]);
    let text = answers[2]["result"]["text"].as_str().unwrap().to_owned();
    assert_eq!(text, "the new text\n", "{answers:#?}");
    let rows = screen(&mut viewer.view);
    assert_eq!(rows[1], "the new text", "{rows:#?}");
}

/// Far down, and also a file that did not change: the place is the one
/// two requests leave.
#[test]
fn a_file_closed_and_opened_in_one_request_is_where_two_requests_leave_it() {
    let commands = close_and_open(path()).to_vec();
    let mut different = Vec::new();
    different.extend(difference(&reading(), Some(&changed()), &commands));
    different.extend(difference(&reading(), None, &commands));
    assert!(different.is_empty(), "{}", different.join("\n"));
}

const CHILD: &str = "PATHLAMP_TEST_REOPEN_STDIN_CHILD";
const LIMIT: Duration = Duration::from_secs(60);
/// Longer than the window in which standard input posts what arrived.
const ARRIVED: Duration = Duration::from_millis(600);

fn wait_for(path: &Path, what: &str) {
    let give_up = Instant::now() + LIMIT;
    while !path.exists() {
        assert!(Instant::now() < give_up, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// In the child: a viewer opens standard input when its first line is
/// there, the batch of `doc.close` and `doc.open` is queued before the
/// second line is written, and the loop takes it only when that line has
/// arrived. So the request comes before the reload that standard input
/// posts.
fn reopen_in_the_child(ended: bool) {
    // The first line is in the pipe.
    std::thread::sleep(ARRIVED);
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
    view.open("-", Glyphs::Unicode).unwrap();
    // What the first line posted is taken.
    std::thread::sleep(ARRIVED);
    let info = ok(&mut view, "doc.info", json!({"path": "-"}));
    assert_eq!(info["revision"], 1, "{info}");
    assert_eq!(screen(&mut view)[1], "first line");

    let request: Vec<Value> = close_and_open(json!("-"))
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
        })
        .collect();
    let (reply, answer) = mpsc::channel();
    let line = json!(request).to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    std::fs::write("opened", "").unwrap();
    wait_for(Path::new("written"), "the second line was never written");
    std::thread::sleep(ARRIVED);
    view.turn().unwrap();
    let answered = answer.try_recv().unwrap();
    assert!(!answered.contains("\"error\""), "{answered}");

    let text = ok(&mut view, "doc.text", json!({"path": "-"}))["text"].clone();
    assert_eq!(text, "first line\nsecond line\n", "the premise");
    let info = ok(&mut view, "doc.info", json!({"path": "-"}));
    assert_eq!(info["complete"], ended, "{info}");
    let rows = screen(&mut view);
    assert_eq!(rows[1..3], ["first line", "second line"], "{rows:#?}");
}

/// Runs the test `name` again in a process whose standard input gets a
/// line, and another once the child has queued its request; the stream
/// ends after it when `ended`, and stays open until the child is done
/// when not.
fn in_child(name: &str, ended: bool) {
    if std::env::var_os(CHILD).is_some() {
        return reopen_in_the_child(ended);
    }
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-reopen-stdin-")
        .tempdir()
        .unwrap();
    let mut child = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(b"first line\n").unwrap();
    let give_up = Instant::now() + LIMIT;
    let mut second = Some(input);
    let mut open = None;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= give_up {
            child.kill().unwrap();
            break;
        }
        if dir.path().join("opened").exists()
            && let Some(mut input) = second.take()
        {
            input.write_all(b"second line\n").unwrap();
            open = (!ended).then_some(input);
            std::fs::write(dir.path().join("written"), "").unwrap();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(open);
    // What a child prints here is smaller than a pipe holds.
    let output = child.wait_with_output().unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{}\n{said}",
        output.status
    );
}

#[test]
fn standard_input_still_open_reopened_in_one_request_shows_what_arrived() {
    in_child(
        "standard_input_still_open_reopened_in_one_request_shows_what_arrived",
        false,
    );
}

#[test]
fn standard_input_ended_reopened_in_one_request_shows_what_arrived() {
    in_child(
        "standard_input_ended_reopened_in_one_request_shows_what_arrived",
        true,
    );
}
