//! A reload keeps the place in a large JSON file whose plan a job makes
//! (release 2, reload-place-while-formatting): through the dispatcher,
//! on a viewer that watches nothing, with `doc.reload` called
//! explicitly.
//!
//! JSON over 256 KiB is formatted by a job; until it ends the view
//! shows the text as written. Nothing is waited for by time: the loop
//! is turned, by commands, until the job is done, with a deadline.
//!
//! The viewer is 60 columns by 20 rows.

mod mouse_common;

use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

/// The size over which a job makes the plan (`INLINE_BYTES`).
const OVER: usize = 256 * 1024;

const RECORDS: usize = 2000;

/// Records of about 140 bytes; with `sep` a newline each key is on a
/// line of its own, with an empty one the array is a single line.
fn records(sep: &str) -> Vec<String> {
    (0..RECORDS)
        .map(|n| {
            format!(
                "{{\"seq\":{n},{sep}\"event\":\"record-{n}\",{sep}\"p\":\"{}\"}}",
                "x".repeat(100)
            )
        })
        .collect()
}

/// Many source lines: a record to five of them.
fn many_lines() -> String {
    format!("[\n{}\n]\n", records("\n").join(",\n"))
}

/// One source line, the whole array.
fn one_line() -> String {
    format!("[{}]\n", records("").join(","))
}

fn reload(view: &mut EventLoop, path: &Path) {
    ok(view, "doc.reload", json!({"path": path.to_str().unwrap()}));
    read_whole(view);
}

fn body(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

fn place(view: &mut EventLoop) -> (u64, u64) {
    let info = info(view);
    (
        info["cursor"].as_u64().unwrap(),
        info["top"].as_u64().unwrap(),
    )
}

fn formatted(view: &mut EventLoop) -> bool {
    info(view)["format"]["formatted"] == json!(true)
}

/// Turns the loop until the view shows the rows.
fn wait_formatted(view: &mut EventLoop) {
    let waiting = Instant::now();
    while !formatted(view) {
        assert!(
            waiting.elapsed() < Duration::from_secs(60),
            "the view never switched: {}",
            info(view)
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The gate a formatting job waits at before it makes its plan: open
/// until a test closes it.
#[derive(Clone)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn set(&self, open: bool) {
        *self.0.0.lock().unwrap() = open;
        self.0.1.notify_all();
    }

    fn wait(&self) {
        let mut open = self.0.0.lock().unwrap();
        while !*open {
            open = self.0.1.wait(open).unwrap();
        }
    }
}

/// What the reader sees and holds: cursor, top, the body of the screen.
fn state_of(view: &mut EventLoop) -> ((u64, u64), Vec<String>) {
    (place(view), body(view))
}

/// A formatted JSON file with the top inside a record, a long way
/// down. The jobs that make plans wait at the gate, which is open.
fn formatted_mid_record(text: &str) -> (EventLoop, TempDir, std::path::PathBuf, Gate) {
    assert!(text.len() > OVER, "the file needs a job: {}", text.len());
    let (dir, path) = file("big.json", text);
    let mut view = viewing_path(&path, SIZE, false);
    let gate = Gate(Arc::new((Mutex::new(true), Condvar::new())));
    let at = gate.clone();
    view.session_mut().hold_formatting(move || at.wait());
    // The default cap on a line (64 KiB) would keep the one-line file
    // as written.
    ok(
        &mut view,
        "config.set",
        json!({"name": "format.max_line", "value": 16_000_000}),
    );
    ok(&mut view, "view.format", json!({"enabled": true}));
    wait_formatted(&mut view);
    for _ in 0..60 {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "page", "count": 1}),
        );
    }
    let inside = |view: &mut EventLoop| {
        let first = body(view)[0].clone();
        !first.starts_with('{') && !first.starts_with("  {") && !first.starts_with("  \"seq\"")
    };
    for _ in 0..8 {
        if inside(&mut view) {
            break;
        }
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": 1}),
        );
    }
    let (_, top) = place(&mut view);
    assert!(top > 500, "the top is far down: {top}");
    assert!(
        inside(&mut view),
        "the top is not inside a record: {:#?}",
        body(&mut view)
    );
    (view, dir, path, gate)
}

/// The file with one record more, which is another revision.
fn grow(path: &Path) {
    let text = std::fs::read_to_string(path).unwrap();
    let at = text.rfind(']').unwrap();
    let grown = format!("{},{{\"seq\":-1}}]\n", text[..at].trim_end());
    std::fs::write(path, grown).unwrap();
}

/// A reload leaves the place and the screen as they were, while the
/// job that makes the plan waits at the gate and after it ends.
/// `append` adds a record first, so that the file is another revision
/// and a job makes its plan.
fn assert_reload_moves_nothing(text: &str, append: bool) {
    let (mut view, _dir, path, gate) = formatted_mid_record(text);
    let before = state_of(&mut view);
    if append {
        grow(&path);
    }
    gate.set(false);
    reload(&mut view, &path);
    let during = info(&mut view);
    if append {
        assert_eq!(
            during["format"]["reason"],
            json!("pending"),
            "the job is running after the reload: {during}"
        );
    }
    gate.set(true);
    wait_formatted(&mut view);
    let after = state_of(&mut view);
    assert_eq!(after.0, before.0, "cursor and top");
    assert_eq!(after.1, before.1, "screen");
}

#[test]
fn a_reload_of_unchanged_large_json_of_many_lines_moves_nothing_once_formatted() {
    assert_reload_moves_nothing(&many_lines(), false);
}

#[test]
fn a_reload_of_unchanged_large_json_of_one_line_moves_nothing_once_formatted() {
    assert_reload_moves_nothing(&one_line(), false);
}

#[test]
fn a_reload_after_a_record_is_appended_to_large_json_of_many_lines_moves_nothing() {
    assert_reload_moves_nothing(&many_lines(), true);
}

#[test]
fn a_reload_after_a_record_is_appended_to_large_json_of_one_line_moves_nothing() {
    assert_reload_moves_nothing(&one_line(), true);
}

#[test]
fn a_motion_while_the_job_runs_wins_over_the_place_held() {
    let (mut view, _dir, path, gate) = formatted_mid_record(&many_lines());
    let held = place(&mut view);
    grow(&path);
    gate.set(false);
    reload(&mut view, &path);
    let during = info(&mut view);
    assert_eq!(
        during["format"]["reason"],
        json!("pending"),
        "the job is running when the reader moves: {during}"
    );
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    gate.set(true);
    wait_formatted(&mut view);
    let (cursor, top) = place(&mut view);
    assert_eq!(cursor, 3, "the cursor is where the reader went");
    assert!(
        top < held.1,
        "the top is where the reader went, not at the held place {held:?}: top {top}"
    );
}

/// Asking for what the reader has asked for already changes nothing: the
/// place held is still the one from before the reload.
#[test]
fn formatting_asked_for_again_while_the_job_runs_keeps_the_place_held() {
    let (mut view, _dir, path, gate) = formatted_mid_record(&one_line());
    let before = state_of(&mut view);
    grow(&path);
    gate.set(false);
    reload(&mut view, &path);
    let again = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(again["reason"], json!("pending"));
    gate.set(true);
    wait_formatted(&mut view);
    assert_eq!(state_of(&mut view), before);
}
