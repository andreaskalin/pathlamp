//! `doc.reload` says `line` when the line the cursor was on is replaced
//! by another record that looks like it (typed-place-after-resize,
//! release 2).

mod mouse_common;
mod mouse_select_common;

use mouse_common::file;
use mouse_select_common::{ok, selecting_path};
use serde_json::json;

/// Sixty records of a log, from number `from`.
fn log(from: usize) -> String {
    let record = |n: usize| {
        format!(
            "{{\"ts\":\"2026-12-24T07:{:02}:{:02}Z\",\"level\":\"info\",\"id\":{},\
             \"msg\":\"request handled\"}}\n",
            n / 60,
            n % 60,
            n * 7919 % 100_000
        )
    };
    (from..from + 60).map(record).collect()
}

#[test]
fn a_rotated_log_is_told_as_found_by_its_line_number() {
    let (_tmp, path) = file("log.txt", &log(0));
    let mut view = selecting_path(&path, 60, 14);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    ok(&mut view, "view.cursor", json!({ "line": 20, "col": 60 }));
    std::fs::write(&path, log(500)).unwrap();
    let reloaded = ok(&mut view, "doc.reload", json!({ "path": path }));
    assert_eq!(reloaded["stage"], json!("line"));
    let at = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(at["line"], json!(20));
}
