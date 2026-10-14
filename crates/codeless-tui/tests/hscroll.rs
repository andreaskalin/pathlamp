//! `view.hscroll` on the virtual client: scrolling a table in the
//! scroll stage sideways with its first column frozen, clamping at the
//! content's width, and restoring the offset on `nav.back`.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// Five columns of unbreakable cells: every column keeps its floor, so
/// the table is laid out in lines wider than the 40 columns.
const TABLE: &str = "\
| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |
";

fn dir() -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-hscroll-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn viewing(text: &str) -> EventLoop {
    let dir = dir();
    std::fs::write(dir.join("other.md"), "# other\n\ntext\n").unwrap();
    let path = dir.join("start.md");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn offset(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["hscroll"]
        .as_u64()
        .unwrap()
}

/// The screen's rows from the table's header on.
fn table_rows(view: &mut EventLoop) -> Vec<String> {
    let lines = ok(view, "view.render", json!({}));
    lines["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap().to_owned())
        .filter(|line| line.contains("name-") || line.contains('─') || line.contains("row"))
        .collect()
}

#[test]
fn hscroll_by_count_moves_the_offset_and_reports_it() {
    let mut view = viewing(TABLE);
    assert_eq!(offset(&mut view), 0);
    let result = ok(&mut view, "view.hscroll", json!({"count": 10}));
    assert_eq!(result["offset"], 10);
    assert_eq!(offset(&mut view), 10);
    ok(&mut view, "view.hscroll", json!({"count": -4}));
    assert_eq!(offset(&mut view), 6);
    ok(&mut view, "view.hscroll", json!({"count": -100}));
    assert_eq!(offset(&mut view), 0, "never left of the content");
}

#[test]
fn hscroll_by_offset_is_absolute() {
    let mut view = viewing(TABLE);
    ok(&mut view, "view.hscroll", json!({"count": 3}));
    ok(&mut view, "view.hscroll", json!({"offset": 12}));
    assert_eq!(offset(&mut view), 12);
}

#[test]
fn hscroll_clamps_at_the_content_s_widest_line() {
    let mut view = viewing(TABLE);
    let result = ok(&mut view, "view.hscroll", json!({"count": 100_000}));
    let max = result["offset"].as_u64().unwrap();
    assert!(max > 0 && max < 100_000);
    assert_eq!(offset(&mut view), max);
    let rows = table_rows(&mut view);
    let last = rows.last().unwrap();
    assert!(
        last.contains("e2-eeeeeeeeeee"),
        "the last cell is reachable: {last}"
    );
    ok(&mut view, "view.hscroll", json!({"count": 1}));
    assert_eq!(offset(&mut view), max, "no blank space past the end");
}

#[test]
fn the_first_column_stays_in_place_for_every_row_while_the_rest_scrolls() {
    let mut view = viewing(TABLE);
    let before = table_rows(&mut view);
    assert_eq!(before.len(), 4, "header, divider and two rows: {before:?}");
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    let after = table_rows(&mut view);
    assert_eq!(after.len(), 4);
    for (before, after) in before.iter().zip(&after) {
        let frozen: String = before.chars().take(15).collect();
        assert_eq!(after.chars().take(15).collect::<String>(), frozen);
    }
    assert!(after[0].starts_with(" name-aaaaaaaa"));
    assert!(after[2].starts_with(" row1-aaaaaaa"));
    assert!(after[3].starts_with(" row2-aaaaaaa"));
    assert_ne!(before[2], after[2], "the body cells moved");
    assert!(
        !after[2].contains("b1-bbbbbbbbbbb"),
        "the second column scrolled out"
    );
}

#[test]
fn the_header_scrolls_with_its_columns_but_keeps_its_first_cell() {
    let mut view = viewing(TABLE);
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    let rows = table_rows(&mut view);
    assert!(rows[0].starts_with(" name-aaaaaaaa"));
    assert!(rows[0].contains("ccccc"), "{}", rows[0]);
    assert!(!rows[0].contains("col-bbbbbbbbbb"), "{}", rows[0]);
}

#[test]
fn lines_that_fit_do_not_scroll() {
    let mut view = viewing(&format!("A short paragraph.\n\n{TABLE}"));
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    let screen = ok(&mut view, "view.render", json!({}));
    assert!(
        screen["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line == "A short paragraph.")
    );
}

#[test]
fn follow_then_back_restores_the_exact_offset() {
    let mut view = viewing(&format!("{TABLE}\n[go](other.md)\n"));
    ok(&mut view, "view.hscroll", json!({"count": 17}));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(offset(&mut view), 0, "the new document starts at the left");
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(offset(&mut view), 17);
}

#[test]
fn a_new_document_starts_at_the_left_edge() {
    let mut view = viewing(TABLE);
    ok(&mut view, "view.hscroll", json!({"count": 17}));
    let other = dir().join("x.md");
    std::fs::write(&other, "text\n").unwrap();
    ok(
        &mut view,
        "doc.open",
        json!({"path": other.to_str().unwrap()}),
    );
    ok(&mut view, "view.info", json!({}));
    assert_eq!(offset(&mut view), 0);
}

#[test]
fn a_session_without_a_client_refuses() {
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    let error = session
        .dispatch("view.hscroll", json!({"count": 1}))
        .unwrap_err();
    assert_eq!(serde_json::to_value(error).unwrap()["code"], 1006);
}

#[test]
fn hscroll_with_neither_or_both_parameters_is_invalid() {
    let mut view = viewing(TABLE);
    assert!(dispatch(&mut view, "view.hscroll", json!({})).is_err());
    assert!(dispatch(&mut view, "view.hscroll", json!({"count": 1, "offset": 2})).is_err());
}

#[test]
fn a_long_source_line_scrolls_as_a_unit() {
    let dir = dir();
    let path = dir.join("long.txt");
    let line: String = ('a'..='z').cycle().take(100).collect();
    std::fs::write(&path, format!("{line}\nshort\n")).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "view.hscroll", json!({"count": 30}));
    let screen = ok(&mut view, "view.render", json!({}));
    let rows: Vec<&str> = screen["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_str().unwrap())
        .collect();
    assert!(rows.contains(&&line[30..70]), "{rows:?}");
    assert_eq!(offset(&mut view), 30);
    ok(&mut view, "view.hscroll", json!({"count": 1000}));
    assert_eq!(offset(&mut view), 60, "the 100 columns less the 40 shown");
}
