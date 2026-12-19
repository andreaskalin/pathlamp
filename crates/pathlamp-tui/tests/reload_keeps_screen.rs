//! A reload keeps the cursor and the screen where they were (release 2,
//! reload-keeps-screen): through the dispatcher, on a viewer that watches
//! nothing, with `doc.reload` called explicitly.
//!
//! The viewer is 60 columns by 20 rows.

mod mouse_common;

use std::path::Path;

use mouse_common::*;
use pathlamp_tui::Size;
use serde_json::{Value, json};
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

/// Six lines of plain text that each wrap to about eight rows.
fn prose(count: usize) -> String {
    (1..=count)
        .map(|n| format!("line-{n} {}\n", "word ".repeat(80)))
        .collect()
}

fn jsonl(count: usize) -> String {
    (1..=count)
        .map(|n| {
            format!(
                "{{\"seq\":{n},\"event\":\"record-{n}\",\"p\":\"{}\"}}\n",
                "x".repeat(210)
            )
        })
        .collect()
}

fn reload(view: &mut pathlamp_tui::EventLoop, path: &Path) {
    ok(view, "doc.reload", json!({"path": path.to_str().unwrap()}));
}

fn goto_line(view: &mut pathlamp_tui::EventLoop, line: u64) {
    ok(view, "view.goto", json!({"target": "line", "value": line}));
}

fn scroll(view: &mut pathlamp_tui::EventLoop, count: i64) {
    ok(view, "view.scroll", json!({"unit": "line", "count": count}));
}

fn body(view: &mut pathlamp_tui::EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

fn row_of(view: &mut pathlamp_tui::EventLoop, needle: &str) -> Option<usize> {
    body(view).iter().position(|r| r.contains(needle))
}

fn place(view: &mut pathlamp_tui::EventLoop) -> (u64, u64) {
    let info = info(view);
    (
        info["cursor"].as_u64().unwrap(),
        info["top"].as_u64().unwrap(),
    )
}

fn viewer(name: &str, text: &str) -> (pathlamp_tui::EventLoop, TempDir, std::path::PathBuf) {
    let (dir, path) = file(name, text);
    let view = viewing_path(&path, SIZE, false);
    (view, dir, path)
}

/// Formatted JSON Lines with the top in the middle of a record and the
/// cursor on a record further down.
fn jsonl_mid_record() -> (pathlamp_tui::EventLoop, TempDir, std::path::PathBuf) {
    let (mut view, dir, path) = viewer("log.jsonl", &jsonl(8));
    assert_eq!(info(&mut view)["format"]["formatted"], json!(true));
    goto_line(&mut view, 8);
    scroll(&mut view, -2);
    let first = body(&mut view)[0].clone();
    assert!(
        !first.starts_with('{') && !first.starts_with("  \"seq\""),
        "the top is not inside a record: {:#?}",
        body(&mut view)
    );
    let (cursor, _) = place(&mut view);
    assert!(cursor >= 6, "the cursor is on a late record: {cursor}");
    (view, dir, path)
}

/// Wrapped plain text with the top in the middle of line 3 and the
/// cursor on line 4, in the middle of the screen.
fn prose_mid_screen() -> (pathlamp_tui::EventLoop, TempDir, std::path::PathBuf) {
    let (mut view, dir, path) = viewer("notes.txt", &prose(6));
    goto_line(&mut view, 3);
    scroll(&mut view, 3);
    ok(&mut view, "view.cursor", json!({"line": 4}));
    let first = body(&mut view)[0].clone();
    assert!(
        !first.starts_with("line-"),
        "the top is not inside a wrapped line: {:#?}",
        body(&mut view)
    );
    assert_eq!(place(&mut view).0, 4);
    let row = row_of(&mut view, "line-4 ").expect("line 4 is on the screen");
    assert!(
        (2..14).contains(&row),
        "the cursor is in the middle of the screen: row {row}"
    );
    (view, dir, path)
}

#[test]
fn a_reload_of_unchanged_formatted_json_lines_moves_nothing() {
    let (mut view, _dir, path) = jsonl_mid_record();
    let before: (Value, Vec<String>) = (info(&mut view), body(&mut view));
    reload(&mut view, &path);
    assert_eq!(info(&mut view)["format"]["formatted"], json!(true));
    let after = (info(&mut view), body(&mut view));
    assert_eq!(after.0["cursor"], before.0["cursor"], "cursor");
    assert_eq!(after.0["top"], before.0["top"], "top");
    assert_eq!(after.1, before.1, "screen");
}

#[test]
fn a_reload_of_unchanged_wrapped_text_moves_nothing() {
    let (mut view, _dir, path) = prose_mid_screen();
    let before: (Value, Vec<String>) = (info(&mut view), body(&mut view));
    reload(&mut view, &path);
    let after = (info(&mut view), body(&mut view));
    assert_eq!(after.0["cursor"], before.0["cursor"], "cursor");
    assert_eq!(after.0["top"], before.0["top"], "top");
    assert_eq!(after.1, before.1, "screen");
}

#[test]
fn a_line_appended_to_formatted_json_lines_moves_nothing() {
    let (mut view, _dir, path) = jsonl_mid_record();
    let before = (info(&mut view), body(&mut view));
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("{\"seq\":9,\"event\":\"record-9\"}\n");
    std::fs::write(&path, text).unwrap();
    reload(&mut view, &path);
    let after = (info(&mut view), body(&mut view));
    assert_eq!(after.0["cursor"], before.0["cursor"], "cursor");
    assert_eq!(after.0["top"], before.0["top"], "top");
    assert_eq!(after.1, before.1, "screen");
}

#[test]
fn a_line_appended_to_wrapped_text_moves_nothing() {
    let (mut view, _dir, path) = prose_mid_screen();
    let before = (info(&mut view), body(&mut view));
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("line-7 appended\n");
    std::fs::write(&path, text).unwrap();
    reload(&mut view, &path);
    let after = (info(&mut view), body(&mut view));
    assert_eq!(after.0["cursor"], before.0["cursor"], "cursor");
    assert_eq!(after.0["top"], before.0["top"], "top");
    assert_eq!(after.1, before.1, "screen");
}

#[test]
fn lines_inserted_above_leave_the_cursor_on_its_text_and_its_row() {
    let (mut view, _dir, path) = prose_mid_screen();
    let row_before = row_of(&mut view, "line-4 ").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let inserted = format!("new-1 {}\nnew-2 short\n{text}", "word ".repeat(40));
    std::fs::write(&path, inserted).unwrap();
    reload(&mut view, &path);
    assert_eq!(place(&mut view).0, 6, "the cursor is on the same text");
    let row_after = row_of(&mut view, "line-4 ");
    assert_eq!(row_after, Some(row_before), "{:#?}", body(&mut view));
}

#[test]
fn a_second_reload_of_the_unchanged_file_keeps_the_jump_to_a_line() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/events.jsonl"),
    )
    .unwrap();
    let (_dir, path) = file("grow.jsonl", &text);
    let mut view = viewing_path(&path, SIZE, false);
    assert_eq!(info(&mut view)["format"]["formatted"], json!(true));
    let appended = format!(
        "{text}{{\"ts\":\"late\",\"event\":\"appended record\",\"p\":\"{}\"}}\n",
        "y".repeat(210)
    );
    std::fs::write(&path, appended).unwrap();
    reload(&mut view, &path);
    goto_line(&mut view, 5);
    reload(&mut view, &path);
    assert_eq!(place(&mut view).0, 5, "cursor");
    let rows = body(&mut view);
    assert!(
        rows.iter()
            .any(|r| r == "  \"event\": \"appended record\","),
        "{rows:#?}"
    );
}
