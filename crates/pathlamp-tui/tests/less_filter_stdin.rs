//! `&` with an empty line on a filtered list of standard input shows the
//! whole of it again.
//!
//! The case runs in a child process: its standard input is a pipe (a
//! terminal is refused).

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const CHILD: &str = "PATHLAMP_TEST_STDIN_CHILD";
const LIMIT: Duration = Duration::from_secs(60);

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

fn keys(view: &mut EventLoop, keys: &str) {
    dispatch(view, "keys.feed", json!({"keys": keys}));
}

fn unfilter_stdin() {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open("-", Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    // The whole of the input has come once its last line is found.
    let give_up = Instant::now() + LIMIT;
    while dispatch(&mut view, "doc.text", json!({}))["text"]
        .as_str()
        .is_none_or(|text| !text.contains("row 80"))
    {
        assert!(Instant::now() < give_up, "the input did not arrive");
        view.turn().unwrap();
    }
    dispatch(&mut view, "keys.profile", json!({"name": "less"}));
    // Three filters, each on the list before it.
    for typed in [
        "&", "r o w", "enter", "&", "h i t", "enter", "j", "&", "4", "enter", "&", "enter",
    ] {
        keys(&mut view, typed);
    }
    let location = dispatch(&mut view, "session.info", json!({}))["location"].take();
    assert_eq!(location["path"], "-");
    assert_eq!(dispatch(&mut view, "view.cursor", json!({}))["line"], 40);
}

#[test]
fn an_empty_line_shows_the_whole_standard_input_again() {
    if std::env::var_os(CHILD).is_some() {
        return unfilter_stdin();
    }
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-unfilter-stdin-")
        .tempdir()
        .unwrap();
    let text: String = (1..=80)
        .map(|n| match n {
            3 | 40 => format!("row {n} hit\n"),
            _ => format!("row {n}\n"),
        })
        .collect();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "an_empty_line_shows_the_whole_standard_input_again",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Smaller than a pipe holds; dropped, so the stream ends.
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let give_up = Instant::now() + LIMIT;
    // What a failing child prints is smaller than a pipe holds.
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= give_up {
            child.kill().unwrap();
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let status = child.wait().unwrap();
    let mut said = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert!(status.success(), "{said}");
}
