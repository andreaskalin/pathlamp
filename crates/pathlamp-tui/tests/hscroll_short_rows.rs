//! A table that misses very many cells has rows that end at their last cell
//! with text. Scrolled sideways, such a row moves with the table's header,
//! also when it fits the screen itself: each cell stays under its column.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::mouse::{Hit, hit};
use pathlamp_tui::{EventLoop, Size, Viewing};
use serde_json::json;

/// Forty columns, the first five called `c0` to `c4`, over a row of three
/// cells and so many rows `x` that their missing cells are left out.
fn table() -> String {
    format!(
        "|c0|c1|c2|c3|c4{}\n{}\n|r0|r1|r2\n{}",
        "|h".repeat(35),
        "|-".repeat(40),
        "x\n".repeat(400)
    )
}

fn viewer(text: &str) -> (EventLoop, tempfile::TempDir) {
    let size = Size {
        width: 40,
        height: 12,
    };
    viewing_file("doc.md", text, size, true)
}

fn line(view: &mut EventLoop, row: usize) -> String {
    let screen = ok(view, "view.render", json!({}));
    screen["lines"][row].as_str().unwrap().to_owned()
}

#[test]
fn the_cells_of_a_short_row_stay_under_their_columns() {
    let (mut view, _tmp) = viewer(&table());
    assert!(line(&mut view, 1).starts_with(" c0 │ c1 │ c2 │ c3 │"));
    assert_eq!(line(&mut view, 3), " r0 │ r1 │ r2");
    ok(&mut view, "view.hscroll", json!({"offset": 5}));
    assert!(line(&mut view, 1).starts_with(" c0 │ c2 │ c3 │"));
    assert_eq!(line(&mut view, 3), " r0 │ r2");
    ok(&mut view, "view.hscroll", json!({"offset": 40}));
    assert_eq!(line(&mut view, 3), " r0 │");
}

#[test]
fn the_mouse_finds_what_a_scrolled_short_row_shows() {
    let md = table();
    let (mut view, _tmp) = viewer(&md);
    ok(&mut view, "view.hscroll", json!({"offset": 5}));
    // The cell of the `r` of `r2`, counted from 1.
    let Hit::Document(Some(cell)) = hit(view.view_mut(), 7, 4) else {
        panic!("no cell of the document");
    };
    assert_eq!(cell.offset, md.find("r2"));
}

/// Below thousands of paragraphs, with the table's header far above the
/// screen: the view then holds only the part of the document near it.
#[test]
fn the_last_row_of_a_table_far_down_moves_too() {
    let md = format!("{}{}|s0|s1|s2\n", "words\n\n".repeat(3000), table());
    let (mut view, _tmp) = viewer(&md);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    ok(&mut view, "view.hscroll", json!({"offset": 5}));
    let info = ok(&mut view, "view.info", json!({}));
    assert!(info["top"].as_u64().unwrap() > 6300, "{info}");
    let row = (1..11)
        .find(|&row| line(&mut view, row).starts_with(" s0"))
        .expect("the last row is on the screen");
    assert_eq!(line(&mut view, row), " s0 │ s2");
    let at = u16::try_from(row).unwrap() + 1;
    let Hit::Document(Some(cell)) = hit(view.view_mut(), 7, at) else {
        panic!("no cell of the document");
    };
    assert_eq!(cell.offset, md.find("s2"));
}

/// A table that is laid out to scroll, as the reader asked, but fits stays
/// where it is while a wider table moves.
#[test]
fn a_table_that_fits_does_not_move() {
    let md = format!("| a | b |\n|---|---|\n| c | d |\n\n{}", table());
    let (mut view, _tmp) = viewer(&md);
    let wrap = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(
        (&wrap["kind"], &wrap["enabled"]),
        (&json!("table"), &json!(false))
    );
    let moved = ok(&mut view, "view.hscroll", json!({"offset": 5}));
    assert_eq!(moved["offset"], 5);
    assert_eq!(line(&mut view, 3), " c │ d");
}
