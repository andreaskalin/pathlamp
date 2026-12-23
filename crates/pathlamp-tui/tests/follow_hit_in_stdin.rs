//! Enter and a link hint on a hit of `search.filter_lines` over standard
//! input show that line of it in the viewer, open or closed since, also
//! beside a file or a directory named `-`.
//!
//! Each case runs in a child process: its standard input is a pipe (a
//! terminal is refused) and its working directory holds nothing, a file
//! or a directory named `-`.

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

/// Line 3 and line 40 hold `hit`.
fn lines() -> String {
    (1..=80)
        .map(|n| match n {
            3 | 40 => format!("row {n} hit\n"),
            _ => format!("row {n}\n"),
        })
        .collect()
}

/// What the working directory holds under the name `-`.
#[derive(Clone, Copy, Debug)]
enum Named {
    Nothing,
    File,
    Directory,
}

/// Runs the test `name` again beside nothing, a file and a directory
/// named `-`, in a process whose standard input is `lines()`, ended;
/// `body` runs there. All failures at once.
fn in_child(name: &str, body: impl FnOnce()) {
    if std::env::var_os(CHILD).is_some() {
        return body();
    }
    let mut failures = String::new();
    for named in [Named::Nothing, Named::File, Named::Directory] {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-tui-follow-stdin-")
            .tempdir()
            .unwrap();
        let work = std::fs::canonicalize(dir.path()).unwrap();
        match named {
            Named::Nothing => {}
            Named::File => std::fs::write(work.join("-"), "from the file\n".repeat(80)).unwrap(),
            Named::Directory => {
                std::fs::create_dir(work.join("-")).unwrap();
                std::fs::write(work.join("-/inside.txt"), "inside\n").unwrap();
            }
        }
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .current_dir(&work)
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
            .write_all(lines().as_bytes())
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
        let mut out = child.stdout.take().unwrap();
        out.read_to_string(&mut said).unwrap();
        let mut err = child.stderr.take().unwrap();
        err.read_to_string(&mut said).unwrap();
        if !status.success() || !said.contains("1 passed") {
            failures.push_str(&format!("--- with {named:?} `-`: {status}\n{said}\n"));
        }
    }
    assert!(failures.is_empty(), "\n{failures}");
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params: params.clone(),
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method} {params}: {e:?}"));
        }
    }
}

/// Types `keys`; every command they run must succeed.
fn keys(view: &mut EventLoop, keys: &str) {
    let fed = ok(view, "keys.feed", json!({ "keys": keys }));
    for dispatched in fed["dispatched"].as_array().unwrap() {
        assert!(dispatched.get("error").is_none(), "{keys}: {dispatched}");
    }
}

/// A viewer on standard input, all of it arrived. One per process: the
/// input can be read once.
fn viewer() -> EventLoop {
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 60,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open("-", Glyphs::Unicode).unwrap();
    let give_up = Instant::now() + LIMIT;
    while ok(&mut view, "doc.info", json!({"path": "-"}))["complete"] != true {
        assert!(Instant::now() < give_up, "the input never ended");
        std::thread::sleep(Duration::from_millis(10));
    }
    ok(&mut view, "doc.reload", json!({"path": "-"}));
    view
}

/// Shows the results of filtering standard input for `hit`, with `-`
/// closed after that when `close`.
fn filtered(view: &mut EventLoop, close: bool) {
    ok(view, "doc.open", json!({"path": "-"}));
    ok(
        view,
        "search.filter_lines",
        json!({"path": "-", "pattern": "hit"}),
    );
    if close {
        ok(view, "doc.close", json!({"path": "-"}));
    }
}

/// The session is at line 40 of `-` and the screen shows it.
fn at_the_hit(view: &mut EventLoop) {
    let at = ok(view, "session.info", json!({}))["location"].clone();
    assert_eq!(at["path"], "-", "{at}");
    assert_eq!(at["pos"]["line"], 40, "{at}");
    let rows: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    let screen = rows.join("\n");
    assert!(screen.contains("row 40 hit"), "{screen}");
    // A line beside it, which the results list does not hold.
    assert!(
        screen.contains("row 39") || screen.contains("row 41"),
        "{screen}"
    );
}

#[test]
fn enter_on_a_hit_in_standard_input_shows_the_line() {
    in_child("enter_on_a_hit_in_standard_input_shows_the_line", || {
        let mut view = viewer();
        for close in [false, true] {
            filtered(&mut view, close);
            keys(&mut view, "j");
            keys(&mut view, "enter");
            at_the_hit(&mut view);
        }
    });
}

#[test]
fn a_hint_on_a_hit_in_standard_input_shows_the_line() {
    in_child("a_hint_on_a_hit_in_standard_input_shows_the_line", || {
        let mut view = viewer();
        for close in [false, true] {
            filtered(&mut view, close);
            let shown = ok(&mut view, "hints.show", json!({}));
            let label = shown["labels"][1]["label"].as_str().unwrap().to_owned();
            ok(&mut view, "hints.type", json!({ "key": label }));
            at_the_hit(&mut view);
        }
    });
}
