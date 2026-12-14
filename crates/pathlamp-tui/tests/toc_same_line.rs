//! The contents pane of a source file whose definitions share one
//! source line (a program wrote it on one line): the pane follows the
//! cursor's row and `view.goto target=heading` steps by source offset.
//!
//! The viewer is 60 columns by 14 rows with the pane open: the one
//! long line wraps over several rows, and the rows that show the start
//! of each function are read off the screen.

mod token_colours_common;

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use token_colours_common::{Viewer, viewing};

const BODY: &str = "let value = compute(first, second, third) + other(fourth, fifth);";
const NAMES: [&str; 3] = ["alpha", "beta", "gamma"];

/// Three functions on one line, each taking more than a row.
fn one_line() -> String {
    format!("fn alpha() {{ {BODY} }} fn beta() {{ {BODY} }} fn gamma() {{ {BODY} }}\n")
}

fn viewer_of(text: &str) -> Viewer {
    let mut viewer = viewing(&[("one.rs", text)]);
    viewer.ok("pane.open", json!({"name": "toc"}));
    let deadline = Instant::now() + Duration::from_secs(60);
    while viewer.ok("doc.outline", json!({}))["complete"] != true {
        assert!(Instant::now() < deadline, "the outline never completed");
        std::thread::sleep(Duration::from_millis(5));
    }
    viewer
}

/// What the screen shows of the document, one string per row: right of
/// the pane's divider, from the first row.
fn document_rows(viewer: &mut Viewer) -> Vec<String> {
    viewer
        .lines()
        .iter()
        .skip(1)
        .map(|row| row.split_once('│').map_or("", |(_, doc)| doc).to_owned())
        .collect()
}

/// The layout row, from 0, that shows `fn <name>`.
fn row_of(viewer: &mut Viewer, name: &str) -> usize {
    let wanted = format!("fn {name}");
    document_rows(viewer)
        .iter()
        .position(|row| row.contains(&wanted))
        .unwrap_or_else(|| panic!("no row shows `{wanted}`"))
}

/// The layout row the cursor is on.
fn cursor_row(viewer: &mut Viewer) -> usize {
    let cursor = viewer.ok("view.cursor", json!({}));
    usize::try_from(cursor["index"].as_u64().unwrap()).unwrap()
}

/// The names the pane marks as selected.
fn selected(viewer: &mut Viewer) -> Vec<String> {
    viewer
        .lines()
        .iter()
        .skip(2)
        .filter_map(|row| row.split('│').next())
        .filter_map(|pane| pane.strip_prefix('>'))
        .map(|name| name.trim().to_owned())
        .collect()
}

fn rows_down(viewer: &mut Viewer, count: u64) {
    viewer.ok(
        "view.goto",
        json!({"target": "row", "direction": "next", "count": count}),
    );
}

fn heading(viewer: &mut Viewer, direction: &str, count: u64) {
    viewer.ok(
        "view.goto",
        json!({"target": "heading", "direction": direction, "count": count}),
    );
}

#[test]
fn the_selection_follows_the_row_the_cursor_is_on() {
    let mut viewer = viewer_of(&one_line());
    let starts: Vec<usize> = NAMES.iter().map(|n| row_of(&mut viewer, n)).collect();
    assert!(starts[0] < starts[1] && starts[1] < starts[2], "{starts:?}");
    let last = document_rows(&mut viewer)
        .iter()
        .rposition(|row| !row.trim().is_empty())
        .unwrap();
    for row in 0..=last {
        if row > 0 {
            rows_down(&mut viewer, 1);
        }
        assert_eq!(cursor_row(&mut viewer), row);
        let reached = starts.iter().rposition(|&start| start <= row);
        let expected: Vec<String> = reached.map(|n| NAMES[n].to_owned()).into_iter().collect();
        assert_eq!(selected(&mut viewer), expected, "on row {row}");
    }
}

#[test]
fn heading_motion_steps_between_entries_of_one_line_and_lands_on_the_row_of_the_start() {
    let mut viewer = viewer_of(&one_line());
    let starts: Vec<usize> = NAMES.iter().map(|n| row_of(&mut viewer, n)).collect();
    heading(&mut viewer, "next", 1);
    assert_eq!(cursor_row(&mut viewer), starts[0]);
    assert_eq!(selected(&mut viewer), ["alpha"]);
    heading(&mut viewer, "next", 1);
    assert_eq!(cursor_row(&mut viewer), starts[1]);
    assert_eq!(selected(&mut viewer), ["beta"]);
    heading(&mut viewer, "next", 1);
    assert_eq!(cursor_row(&mut viewer), starts[2]);
    assert_eq!(selected(&mut viewer), ["gamma"]);
    heading(&mut viewer, "prev", 1);
    assert_eq!(cursor_row(&mut viewer), starts[1]);
    assert_eq!(selected(&mut viewer), ["beta"]);
    heading(&mut viewer, "prev", 1);
    assert_eq!(cursor_row(&mut viewer), starts[0]);
    assert_eq!(selected(&mut viewer), ["alpha"]);
}

#[test]
fn heading_motion_with_a_count_steps_that_many_entries_of_one_line() {
    let mut viewer = viewer_of(&one_line());
    let starts: Vec<usize> = NAMES.iter().map(|n| row_of(&mut viewer, n)).collect();
    heading(&mut viewer, "next", 2);
    assert_eq!(cursor_row(&mut viewer), starts[1]);
    assert_eq!(selected(&mut viewer), ["beta"]);
    heading(&mut viewer, "next", 2);
    assert_eq!(cursor_row(&mut viewer), starts[2], "as far as there is");
    heading(&mut viewer, "prev", 2);
    assert_eq!(cursor_row(&mut viewer), starts[0]);
    assert_eq!(selected(&mut viewer), ["alpha"]);
}

#[test]
fn a_cursor_above_the_first_entry_selects_none_and_the_first_step_goes_to_it() {
    let text = format!("// three functions on the line below\n{}", one_line());
    let mut viewer = viewer_of(&text);
    assert!(selected(&mut viewer).is_empty());
    let alpha = row_of(&mut viewer, "alpha");
    heading(&mut viewer, "next", 1);
    assert_eq!(cursor_row(&mut viewer), alpha);
    assert_eq!(selected(&mut viewer), ["alpha"]);
    heading(&mut viewer, "prev", 1);
    assert_eq!(cursor_row(&mut viewer), alpha, "nothing before the first");
    assert_eq!(selected(&mut viewer), ["alpha"]);
}

#[test]
fn one_entry_per_line_is_stepped_by_line_as_before() {
    let text = "fn one() {}\n\nfn two() {}\n\nfn three() {}\n";
    let mut viewer = viewer_of(text);
    let line =
        |viewer: &mut Viewer| -> Value { viewer.ok("view.cursor", json!({}))["line"].clone() };
    heading(&mut viewer, "next", 1);
    assert_eq!(line(&mut viewer), 3, "past the line the cursor is on");
    heading(&mut viewer, "next", 2);
    assert_eq!(line(&mut viewer), 5, "as far as there is");
    assert_eq!(selected(&mut viewer), ["three"]);
    heading(&mut viewer, "prev", 1);
    assert_eq!(line(&mut viewer), 3);
}
