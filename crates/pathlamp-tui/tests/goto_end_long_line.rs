//! `G` (`view.goto target=line` with no value) goes to the last row of
//! the last source line, not to its first: in a document of one source
//! line wrapped to many rows, or formatted to many, that is the end of
//! the file. Going to a line number keeps the first row of the line.
//! The same holds for a line of several pieces, which the viewer lays
//! out a few at a time, and with line numbers on only the first row of
//! such a line is numbered, also where the window starts inside it
//! (long-line-layout-cost).
//!
//! The viewer is 30 columns by 10 rows: the breadcrumbs bar, 8 rows of
//! document and the status line.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 30,
    height: 10,
};

/// The layout line the cursor is on (`view.cursor`'s `index`).
fn cursor_row(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

fn document_rows(view: &mut EventLoop) -> u64 {
    info(view)["document"]["rows"].as_u64().unwrap()
}

/// The last row of the document is on screen, holds `end`, and the
/// cursor is on it.
fn assert_at_the_end(view: &mut EventLoop, end: &str) {
    let shown = screen(view);
    let last_row = &shown[shown.len() - 2];
    assert!(last_row.contains(end), "{shown:?}");
    let rows = document_rows(view);
    assert_eq!(
        cursor_row(view),
        top(view) + rows - 1,
        "cursor on the last row: {shown:?}"
    );
    assert!(top(view) > 0, "{shown:?}");
    assert_eq!(cursor(view), 1);
}

#[test]
fn g_in_one_wrapped_line_goes_to_its_last_row() {
    let text = format!("{}END\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    assert_eq!(cursor_row(&mut view), 0);
    ok(&mut view, "view.goto", json!({"target": "line"}));
    assert_at_the_end(&mut view, "END");
}

#[test]
fn the_g_key_goes_to_the_last_row_of_one_wrapped_line() {
    let text = format!("{}END\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    key(&mut view, "G");
    assert_at_the_end(&mut view, "END");
}

#[test]
fn g_in_formatted_one_line_json_goes_to_the_last_row() {
    let items: Vec<String> = (0..40).map(|n| format!("\"k{n}\":{n}")).collect();
    let text = format!("{{{},\"zlast\":true}}\n", items.join(","));
    let (mut view, _tmp) = viewing_file("data.json", &text, SIZE, false);
    ok(&mut view, "view.format", json!({"enabled": true}));
    ok(&mut view, "view.goto", json!({"target": "line"}));
    let shown = screen(&mut view);
    assert!(shown[shown.len() - 3].contains("zlast"), "{shown:?}");
    assert!(shown[shown.len() - 2].starts_with('}'), "{shown:?}");
    let rows = document_rows(&mut view);
    assert_eq!(
        cursor_row(&mut view),
        top(&mut view) + rows - 1,
        "{shown:?}"
    );
}

#[test]
fn g_in_a_document_of_short_lines_still_ends_on_the_last_line() {
    let text = (1..=30).map(|n| format!("line {n}\n")).collect::<String>();
    let (mut view, _tmp) = viewing_file("short.txt", &text, SIZE, false);
    ok(&mut view, "view.goto", json!({"target": "line"}));
    assert_eq!(cursor(&mut view), 30);
    assert_eq!(cursor_row(&mut view), 29);
}

#[test]
fn going_to_a_line_number_lands_on_the_first_row_of_the_line() {
    let text = format!("first\n{}END\nlast\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 2}),
    );
    assert_eq!(cursor(&mut view), 2);
    assert_eq!(cursor_row(&mut view), 1);
    assert_eq!(top(&mut view), 1);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    assert_eq!(cursor_row(&mut view), 0);
}

#[test]
fn going_to_the_only_line_by_number_stays_on_its_first_row() {
    let text = format!("{}END\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    assert_eq!(cursor_row(&mut view), 0);
    assert_eq!(top(&mut view), 0);
}

/// A line of four pieces (`pathlamp_layout::PIECE_BYTES` each, at most;
/// long-line-layout-cost): words, and `END` at its end, away from a cut.
fn several_pieces() -> String {
    let words = "word ".repeat((pathlamp_layout::PIECE_BYTES * 4 - 1000) / 5);
    format!("{words}END")
}

#[test]
fn g_in_one_line_of_several_pieces_goes_to_its_last_row() {
    let text = format!("{}\n", several_pieces());
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    key(&mut view, "G");
    assert_at_the_end(&mut view, "END");
}

#[test]
fn going_to_a_line_of_several_pieces_by_number_lands_on_its_first_row() {
    let text = format!("first\n{}\nlast\n", several_pieces());
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    key(&mut view, "G");
    assert_eq!(cursor(&mut view), 3);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 2}),
    );
    assert_eq!(cursor(&mut view), 2);
    assert_eq!(cursor_row(&mut view), 1);
    let shown = screen(&mut view);
    assert!(shown[1].starts_with("word word"), "{shown:?}");
}

/// A viewer on `text` saved as `name`, with line numbers on.
fn numbered(name: &str, text: &str) -> (EventLoop, tempfile::TempDir) {
    let (dir, path) = file(name, text);
    let mut session = pathlamp_core::Session::with_extensions(&[pathlamp_tui::register]);
    session
        .dispatch(
            "config.set",
            json!({"name": "view.line_numbers", "value": true}),
        )
        .unwrap();
    let mut view = pathlamp_tui::EventLoop::new(
        session,
        pathlamp_tui::Client::new_virtual(caps(false)),
        SIZE,
    );
    pathlamp_tui::Viewing::open(
        &mut view,
        path.to_str().unwrap(),
        pathlamp_layout::Glyphs::Unicode,
    )
    .unwrap();
    view.draw().unwrap();
    (view, dir)
}

/// The document rows of the screen: the rows between the breadcrumbs
/// bar and the status line.
fn document_lines(view: &mut EventLoop) -> Vec<String> {
    let shown = screen(view);
    shown[1..shown.len() - 1].to_vec()
}

#[test]
fn with_line_numbers_only_the_first_row_of_a_line_of_several_pieces_is_numbered() {
    let text = format!("first\n{}\nlast\n", several_pieces());
    let (mut view, _tmp) = numbered("long.txt", &text);
    let shown = document_lines(&mut view);
    assert!(shown[0].starts_with("1 first"), "{shown:?}");
    assert!(shown[1].starts_with("2 word"), "{shown:?}");
    assert!(shown[2].starts_with("  "), "{shown:?}");
    // Far into the line, where the window starts inside it, and at its
    // end: no row of it is numbered but the first.
    for (method, params) in [
        ("view.scroll", json!({"unit": "page", "count": 900})),
        ("view.scroll", json!({"unit": "page", "count": 900})),
        ("view.goto", json!({"target": "line"})),
    ] {
        ok(&mut view, method, params.clone());
        let shown = document_lines(&mut view);
        for row in &shown {
            assert!(
                row.starts_with("  ") || row.starts_with("3 last"),
                "{method} {params}: {shown:?}"
            );
        }
    }
    let shown = document_lines(&mut view);
    assert!(shown.last().unwrap().starts_with("3 last"), "{shown:?}");
}
