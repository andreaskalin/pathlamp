//! A large JSON file is formatted by a job (code 6, format-large-job),
//! on the virtual client through the dispatcher: `view.format` answers
//! `pending` with the job at once, the view shows the file as written
//! until the job is done and then switches on the place it was on, a
//! line longer than `format.max_line` is `too_long`, and a reload
//! cancels the job.
//!
//! The viewer is 60 columns by 20 rows. A test holds the job's worker
//! with `Session::hold_formatting`.

mod mouse_common;

use std::sync::{Arc, Condvar, Mutex};

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};

#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn wait(&self) {
        let (open, changed) = &*self.0;
        let mut open = open.lock().unwrap();
        while !*open {
            open = changed.wait(open).unwrap();
        }
    }

    fn open(&self) {
        let (open, changed) = &*self.0;
        *open.lock().unwrap() = true;
        changed.notify_all();
    }
}

/// One line of JSON, over 256 KiB: `{"id":N,"label":"item N"}` records.
fn large() -> String {
    let items: Vec<String> = (0..12_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    format!("[{}]\n", items.join(","))
}

/// A viewer on `text` saved as `big.json`, its formatting job held, the
/// options set before it opens.
fn viewing(text: &str, options: &[(&str, Value)]) -> (EventLoop, Gate, tempfile::TempDir) {
    let (dir, path) = file("big.json", text);
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let gate = Gate::default();
    let at = gate.clone();
    session.hold_formatting(move || at.wait());
    // The cap these tests were written for: the default (64 KiB) is
    // below the size that needs a job, so a large one-line file would
    // only ever be `too_long`. A test of the cap sets its own.
    session
        .dispatch(
            "config.set",
            json!({"name": "format.max_line", "value": 1_048_576}),
        )
        .unwrap();
    for (name, value) in options {
        session
            .dispatch("config.set", json!({"name": name, "value": value}))
            .unwrap();
    }
    let size = Size {
        width: 60,
        height: 20,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    (view, gate, dir)
}

fn never() -> [(&'static str, Value); 1] {
    [("format.auto", json!("never"))]
}

fn info(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["format"].clone()
}

/// Turns the loop, by `job.status`, until the job is no longer running
/// (`job.wait` needs a socket, which the virtual client has not).
fn until_done(view: &mut EventLoop, job: &str) {
    let started = std::time::Instant::now();
    while ok(view, "job.status", json!({"job": job}))["state"] == json!("running") {
        assert!(started.elapsed().as_secs() < 60, "the job never finished");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn shows(view: &mut EventLoop, text: &str) -> bool {
    screen(view).iter().any(|row| row.contains(text))
}

#[test]
fn view_format_is_pending_with_the_job_and_the_view_stays_as_written() {
    let (mut view, gate, _dir) = viewing(&large(), &never());
    let result = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(result["formatted"], json!(false), "{result}");
    assert_eq!(result["reason"], json!("pending"), "{result}");
    assert_eq!(result["enabled"], json!(true), "{result}");
    let job = result["job"].as_str().expect("the job's id").to_owned();
    let status = ok(&mut view, "job.status", json!({"job": job}));
    assert_eq!(status["state"], json!("running"), "{status}");
    assert_eq!(status["command"], json!("doc.format"), "{status}");
    // `view.info` says the same without the job.
    assert_eq!(
        info(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": false, "reason": "pending"})
    );
    // Still the file as written.
    assert!(shows(&mut view, "[{\"id\":0,\"label\":\"item 0\"}"));
    gate.open();
}

#[test]
fn when_the_job_is_done_view_info_says_formatted() {
    let (mut view, gate, _dir) = viewing(&large(), &never());
    let result = ok(&mut view, "view.format", json!({"enabled": true}));
    let job = result["job"].as_str().unwrap().to_owned();
    gate.open();
    until_done(&mut view, &job);
    assert_eq!(
        info(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    assert!(
        shows(&mut view, "\"label\": \"item 0\""),
        "{:?}",
        screen(&mut view)
    );
}

#[test]
fn the_view_switches_on_the_offset_the_cursor_was_on() {
    let text = large();
    let (mut view, gate, _dir) = viewing(&text, &never());
    let col = text.find("\"label\":\"item 9000\"").unwrap() + 1;
    let placed = ok(&mut view, "view.cursor", json!({"line": 1, "col": col}));
    let offset = placed["offset"].clone();
    let result = ok(&mut view, "view.format", json!({"enabled": true}));
    let job = result["job"].as_str().unwrap().to_owned();
    assert!(shows(&mut view, "item 9000"), "{:?}", screen(&mut view));
    gate.open();
    until_done(&mut view, &job);
    assert_eq!(info(&mut view)["formatted"], json!(true));
    assert_eq!(ok(&mut view, "view.cursor", json!({}))["offset"], offset);
    assert!(
        shows(&mut view, "\"label\": \"item 9000\""),
        "{:?}",
        screen(&mut view)
    );
}

#[test]
fn a_minified_large_file_opens_with_the_job_started() {
    let (mut view, gate, _dir) = viewing(&large(), &[]);
    assert_eq!(
        info(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": false, "reason": "pending"})
    );
    gate.open();
    let started = std::time::Instant::now();
    while info(&mut view)["formatted"] != json!(true) {
        assert!(started.elapsed().as_secs() < 60, "{:?}", info(&mut view));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(
        shows(&mut view, "\"label\": \"item 0\""),
        "{:?}",
        screen(&mut view)
    );
}

#[test]
fn a_line_over_the_cap_is_too_long_and_shown_as_written() {
    let text = large();
    let options = [
        ("format.auto", json!("never")),
        ("format.max_line", json!(100_000)),
    ];
    let (mut view, _gate, _dir) = viewing(&text, &options);
    let result = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(result["formatted"], json!(false), "{result}");
    assert_eq!(result["reason"], json!("too_long"), "{result}");
    assert_eq!(result.get("job"), None, "{result}");
    // The status line is 60 columns: it holds the start of the message.
    assert!(
        screen(&mut view)
            .last()
            .unwrap()
            .contains("not formatted: a line of"),
        "{:?}",
        screen(&mut view)
    );
    assert!(shows(&mut view, "[{\"id\":0,\"label\":\"item 0\"}"));
}

#[test]
fn a_reload_cancels_the_job_and_the_view_goes_on_as_written() {
    let text = large();
    let (mut view, gate, dir) = viewing(&text, &never());
    let result = ok(&mut view, "view.format", json!({"enabled": true}));
    let old = result["job"].as_str().unwrap().to_owned();
    std::fs::write(dir.path().join("big.json"), format!("{text}\n")).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    read_whole(&mut view);
    let status = ok(&mut view, "job.status", json!({"job": old}));
    assert_eq!(status["state"], json!("cancelled"), "{status}");
    // The view asked for the rows still and has a new job.
    let again = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(again["reason"], json!("pending"), "{again}");
    assert_ne!(again["job"].as_str().unwrap(), old);
    gate.open();
}
