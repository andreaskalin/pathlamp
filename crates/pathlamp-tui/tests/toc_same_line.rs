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

/// Walks the cursor one row down without the column cursor: scrolling
/// from the top moves it to the scroll margin first.
fn row_down(viewer: &mut Viewer) {
    viewer.ok("view.scroll", json!({"unit": "line"}));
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
    assert!(starts[1] <= 3, "the cursor reaches the row of the second");
    for row in 0..=starts[1] {
        if row > 0 {
            row_down(&mut viewer);
        }
        assert_eq!(cursor_row(&mut viewer), row);
        let reached = starts.iter().rposition(|&start| start <= row);
        let expected: Vec<String> = reached.map(|n| NAMES[n].to_owned()).into_iter().collect();
        assert_eq!(selected(&mut viewer), expected, "on row {row}");
    }
}

#[test]
fn the_selection_follows_the_character_of_the_column_cursor() {
    let mut viewer = viewer_of(&one_line());
    let starts: Vec<u64> = NAMES
        .iter()
        .map(|name| u64::try_from(one_line().find(&format!("fn {name}")).unwrap() + 3).unwrap())
        .collect();
    viewer.ok("view.column", json!({}));
    for _ in 0..40 {
        let at = viewer.ok("view.cursor", json!({}))["offset"]
            .as_u64()
            .unwrap();
        // Before the first entry on the line, the line has reached it.
        let reached = starts.iter().rposition(|&start| start <= at).or(Some(0));
        let expected: Vec<String> = reached.map(|n| NAMES[n].to_owned()).into_iter().collect();
        assert_eq!(selected(&mut viewer), expected, "at offset {at}");
        viewer.ok(
            "view.goto",
            json!({"target": "word", "direction": "next", "count": 2}),
        );
    }
}

#[test]
fn heading_motion_steps_between_entries_of_one_line_and_lands_on_the_row_of_the_start() {
    let mut viewer = viewer_of(&one_line());
    let starts: Vec<usize> = NAMES.iter().map(|n| row_of(&mut viewer, n)).collect();
    assert_eq!(selected(&mut viewer), ["alpha"], "the first row is in it");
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
    assert_eq!(cursor_row(&mut viewer), starts[2]);
    assert_eq!(selected(&mut viewer), ["gamma"]);
    heading(&mut viewer, "prev", 5);
    assert_eq!(cursor_row(&mut viewer), starts[0], "as far as there is");
    assert_eq!(selected(&mut viewer), ["alpha"]);
    heading(&mut viewer, "next", 1);
    heading(&mut viewer, "next", 1);
    heading(&mut viewer, "prev", 2);
    assert_eq!(cursor_row(&mut viewer), starts[0]);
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

#[test]
fn a_heading_step_selects_its_entry_though_later_entries_share_the_row() {
    let mut viewer = viewer_of("fn a() {} fn b() {} fn c() {}\n");
    assert_eq!(selected(&mut viewer), ["a"]);
    heading(&mut viewer, "next", 1);
    assert_eq!(
        selected(&mut viewer),
        ["b"],
        "not the last entry of the row"
    );
    heading(&mut viewer, "next", 1);
    assert_eq!(selected(&mut viewer), ["c"]);
    heading(&mut viewer, "prev", 1);
    assert_eq!(selected(&mut viewer), ["b"]);
}

#[test]
fn after_a_relayout_the_entry_is_the_one_stepped_to_until_the_cursor_moves_off_it() {
    let mut viewer = viewer_of(&one_line());
    heading(&mut viewer, "next", 1);
    assert_eq!(selected(&mut viewer), ["beta"]);
    // Narrower, the cursor stays on its text, on another row.
    let before = cursor_row(&mut viewer);
    viewer.ok("view.resize", json!({"width": 30, "height": 14}));
    viewer.view.draw().unwrap();
    assert!(cursor_row(&mut viewer) > before);
    assert_eq!(selected(&mut viewer), ["beta"]);
    // A row that shows text of alpha only.
    viewer.ok("view.cursor", json!({"line": 1}));
    assert_eq!(cursor_row(&mut viewer), 0);
    assert_eq!(selected(&mut viewer), ["alpha"]);
}
