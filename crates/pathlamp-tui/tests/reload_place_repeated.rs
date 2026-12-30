//! Several reloads while the job that makes the plan of a large JSON
//! file runs (an agent writing repeatedly) keep the place the reader
//! had before the first, not one taken from the text as written in
//! between (release 2, reload-place-while-formatting).
//!
//! The viewer is 60 columns by 20 rows.

mod mouse_common;
mod mouse_select_common;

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

/// Reloads `count` times while the job waits at the gate, a record
/// appended each time, and the plan is made after.
fn assert_repeated_reloads_move_nothing(text: &str, count: usize) {
    let (mut view, _dir, path, gate) = formatted_mid_record(text);
    let before = state_of(&mut view);
    gate.set(false);
    for _ in 0..count {
        grow(&path);
        reload(&mut view, &path);
        let during = info(&mut view);
        assert_eq!(during["format"]["reason"], json!("pending"), "{during}");
    }
    gate.set(true);
    wait_formatted(&mut view);
    let after = state_of(&mut view);
    assert_eq!(after.0, before.0, "cursor and top");
    assert_eq!(after.1, before.1, "screen");
}

#[test]
fn three_reloads_while_the_job_runs_keep_the_place_in_large_json_of_many_lines() {
    assert_repeated_reloads_move_nothing(&many_lines(), 3);
}

#[test]
fn three_reloads_while_the_job_runs_keep_the_place_in_large_json_of_one_line() {
    assert_repeated_reloads_move_nothing(&one_line(), 3);
}

#[test]
fn a_scroll_while_the_job_runs_after_several_reloads_wins_over_the_place_held() {
    let (mut view, _dir, path, gate) = formatted_mid_record(&many_lines());
    let before = place(&mut view);
    gate.set(false);
    for _ in 0..2 {
        grow(&path);
        reload(&mut view, &path);
    }
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": -3}),
    );
    let scrolled = place(&mut view);
    gate.set(true);
    wait_formatted(&mut view);
    let (_, top) = place(&mut view);
    assert!(
        top < before.1 && scrolled.1 < before.1,
        "the top follows the reader, not the held {before:?}: {top}"
    );
}

/// The line and column of the session's cursor.
fn session_cursor(view: &mut EventLoop) -> (u64, u64) {
    let pos = &ok(view, "session.info", json!({}))["location"]["pos"];
    (pos["line"].as_u64().unwrap(), pos["col"].as_u64().unwrap())
}

#[test]
fn a_motion_of_the_column_cursor_along_its_row_while_the_job_runs_wins_over_the_place_held() {
    let (mut view, _dir, path, gate) = formatted_mid_record(&one_line());
    ok(&mut view, "view.column", json!({"enabled": true}));
    gate.set(false);
    grow(&path);
    reload(&mut view, &path);
    let during = info(&mut view);
    assert_eq!(during["format"]["reason"], json!("pending"), "{during}");
    let (line, col) = session_cursor(&mut view);
    // The view settles on the cursor first, then moves along its row.
    ok(&mut view, "view.cursor", json!({"line": line, "col": col}));
    let row = place(&mut view);
    ok(
        &mut view,
        "view.cursor",
        json!({"line": line, "col": col + 1}),
    );
    assert_eq!(place(&mut view), row, "the move stays on the same row");
    let moved = session_cursor(&mut view);
    assert_eq!(moved, (line, col + 1), "the reader moved");
    gate.set(true);
    wait_formatted(&mut view);
    assert_eq!(session_cursor(&mut view), moved, "where the reader moved");
    assert!(
        !mouse_select_common::highlight(&view, SIZE.width, SIZE.height).is_empty(),
        "the column cursor is on the screen: {:#?}",
        body(&mut view)
    );
}

#[test]
fn a_column_cursor_that_was_on_before_the_reload_stays_where_it_was_once_formatted() {
    let (mut view, _dir, path, gate) = formatted_mid_record(&many_lines());
    ok(&mut view, "view.column", json!({"enabled": true}));
    let before = session_cursor(&mut view);
    let screen = state_of(&mut view);
    gate.set(false);
    grow(&path);
    reload(&mut view, &path);
    let during = info(&mut view);
    assert_eq!(during["format"]["reason"], json!("pending"), "{during}");
    gate.set(true);
    wait_formatted(&mut view);
    assert_eq!(session_cursor(&mut view), before, "the column cursor");
    assert_eq!(state_of(&mut view), screen, "cursor, top and screen");
    assert!(
        !mouse_select_common::highlight(&view, SIZE.width, SIZE.height).is_empty(),
        "the column cursor is on the screen"
    );
}
