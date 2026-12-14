//! JSON Lines (code 6, format-jsonl), on the virtual client through
//! the dispatcher: each record is formatted on its own, a line that is
//! not JSON is shown as written behind `!`, a record keeps its source
//! line number, and a log that grows keeps its formatting.
//!
//! The viewer is 60 columns by 40 rows.

mod mouse_common;

use std::path::{Path, PathBuf};

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/data")
        .join(name)
}

fn opened(path: &Path) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 60,
        height: 40,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn format_info(view: &mut EventLoop) -> Value {
    info(view)["format"].clone()
}

/// The screen's document rows, without the breadcrumbs and status line.
fn body(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

fn row_of(view: &mut EventLoop, needle: &str) -> usize {
    body(view)
        .iter()
        .position(|r| r.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} is not on the screen: {:#?}", screen(view)))
}

#[test]
fn records_are_indented_with_one_blank_row_between_them() {
    let mut view = opened(&fixture("events.jsonl"));
    assert_eq!(
        format_info(&mut view),
        json!({"kind": "jsonl", "enabled": true, "formatted": true})
    );
    let rows = body(&mut view);
    let first = row_of(&mut view, "\"order\": {");
    assert!(rows[first].contains("  \"order\": {"), "{rows:#?}");
    let second = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.contains("\"event\": \"order placed\""))
        .map(|(i, _)| i)
        .nth(1)
        .unwrap_or_else(|| panic!("{rows:#?}"));
    // The record ends with its closing brace, a blank row, and the next
    // record opens.
    let close = rows[..second]
        .iter()
        .rposition(|r| r.trim() == "}")
        .unwrap();
    assert_eq!(rows[close + 1].trim(), "", "{rows:#?}");
    assert_eq!(rows[close + 2].trim(), "{", "{rows:#?}");
    assert_eq!(
        rows[close + 3],
        "  \"ts\": \"2026-12-14T09:02:00Z\",",
        "{rows:#?}"
    );
}

#[test]
fn a_line_that_does_not_parse_is_shown_as_written_behind_a_bang() {
    let (_tmp, path) = file(
        "log.jsonl",
        &format!(
            "{{\"a\":1,\"p\":\"{pad}\"}}\nthis is not json\n{{\"b\":2,\"p\":\"{pad}\"}}\n",
            pad = "x".repeat(210)
        ),
    );
    let mut view = opened(&path);
    assert_eq!(format_info(&mut view)["formatted"], json!(true));
    let rows = body(&mut view);
    assert!(rows.iter().any(|r| r == "! this is not json"), "{rows:#?}");
    assert!(rows.iter().any(|r| r == "  \"a\": 1,"), "{rows:#?}");
    assert!(rows.iter().any(|r| r == "  \"b\": 2,"), "{rows:#?}");
}

#[test]
fn a_record_maps_to_its_line() {
    let mut view = opened(&fixture("events.jsonl"));
    ok(&mut view, "search.start", json!({"pattern": "c-3"}));
    let row = row_of(&mut view, "\"customer\": \"c-3\"");
    assert_eq!(cursor(&mut view), 3);
    // The cursor is on the row that shows the match.
    let rows = body(&mut view);
    assert!(rows[row].contains("c-3"), "{rows:#?}");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    assert_eq!(cursor(&mut view), 3);
    let rows = body(&mut view);
    let opener = rows
        .iter()
        .position(|r| r.contains("\"ts\": \"2026-12-14T09:03:00Z\""))
        .unwrap();
    assert_eq!(rows[opener - 1].trim(), "{", "{rows:#?}");
}

#[test]
fn an_appended_line_is_formatted_after_a_reload() {
    let text = std::fs::read_to_string(fixture("events.jsonl")).unwrap();
    let (_tmp, path) = file("grow.jsonl", &text);
    let mut view = opened(&path);
    assert_eq!(format_info(&mut view)["formatted"], json!(true));
    let appended = format!(
        "{text}{{\"ts\":\"late\",\"event\":\"appended record\",\"p\":\"{}\"}}\n",
        "y".repeat(210)
    );
    std::fs::write(&path, appended).unwrap();
    ok(
        &mut view,
        "doc.reload",
        json!({"path": path.to_str().unwrap()}),
    );
    assert_eq!(format_info(&mut view)["formatted"], json!(true));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 5}),
    );
    let rows = body(&mut view);
    assert!(
        rows.iter()
            .any(|r| r == "  \"event\": \"appended record\","),
        "{rows:#?}"
    );
}

#[test]
fn two_json_values_on_two_lines_with_no_name_are_json_lines() {
    let (_tmp, path) = file("stdin", "{\"a\":1}\n{\"b\":2}\n");
    let mut view = opened(&path);
    assert_eq!(format_info(&mut view)["kind"], json!("jsonl"));
}

#[test]
fn prose_that_starts_with_a_brace_is_not_json_lines() {
    let (_tmp, path) = file("notes.txt", "{ this is prose\nand more prose\n");
    let mut view = opened(&path);
    let kind = format_info(&mut view)["kind"].clone();
    assert_ne!(kind, json!("jsonl"));
}
