//! The search highlight on the virtual client where the document is
//! wider than the screen: a line scrolled sideways, the frozen first
//! column of a table, and a match cut off at the right edge.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing_text(text: &str, name: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-highlight-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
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

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({"keys": keys}));
}

/// Searches for `pattern` and accepts it, so the marks stay.
fn search(view: &mut EventLoop, pattern: &str) {
    key(view, "/");
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": pattern}),
    );
    key(view, "enter");
}

/// Lines chopped at the edge, not wrapped (`-S`): a match across the
/// edge of a wrapping line is in `wrap_long_lines.rs`.
fn chop(view: &mut EventLoop) {
    ok(
        view,
        "config.set",
        json!({"name": "view.wrap", "value": false}),
    );
}

fn scroll_to(view: &mut EventLoop, offset: u64) {
    ok(view, "view.hscroll", json!({"offset": offset}));
}

/// The first `rows` document rows: each cell `R` when drawn reversed,
/// `.` otherwise, then `|` and the row's text.
fn marks(view: &mut EventLoop, rows: usize) -> Vec<String> {
    let screen = ok(view, "view.render", json!({}));
    let text: Vec<String> = serde_json::from_value(screen["lines"].clone()).unwrap();
    (0..rows)
        .map(|y| {
            let row: String = (0..40u16)
                .map(|x| {
                    let style = view
                        .front_end()
                        .style_at(x, u16::try_from(y + 1).unwrap())
                        .unwrap();
                    if style.reverse { 'R' } else { '.' }
                })
                .collect();
            format!("{row}|{}", text[y + 1])
        })
        .collect()
}

/// The mask of a row of `marks`: `R` at the given columns.
fn mask(columns: &[(usize, usize)]) -> String {
    (0..40)
        .map(|x| {
            if columns.iter().any(|&(from, to)| (from..to).contains(&x)) {
                'R'
            } else {
                '.'
            }
        })
        .collect()
}

fn mask_of(row: &str) -> &str {
    row.split('|').next().unwrap()
}

/// A line of 72 columns with the needle at columns 30 and 66, one of
/// exactly 40 with it at 4, and a short one with it at 6.
fn lines() -> String {
    let wide = format!("{}NEEDLE{}NEEDLE", "a".repeat(30), "b".repeat(30));
    let exact = format!("{}NEEDLE{}", "c".repeat(4), "d".repeat(30));
    assert_eq!((wide.len(), exact.len()), (72, 40));
    format!("{wide}\n{exact}\nshort NEEDLE\n")
}

#[test]
fn an_unscrolled_line_marks_the_matches_in_view_and_cuts_one_at_the_right_edge() {
    let (mut view, _tmp) = viewing_text(&lines(), "wide.txt");
    chop(&mut view);
    search(&mut view, "NEEDLE");
    let rows = marks(&mut view, 3);
    assert_eq!(mask_of(&rows[0]), mask(&[(30, 36)]), "{rows:#?}");
    assert_eq!(mask_of(&rows[1]), mask(&[(4, 10)]), "{rows:#?}");
    assert_eq!(mask_of(&rows[2]), mask(&[(6, 12)]), "{rows:#?}");
}

#[test]
fn a_match_across_the_right_edge_is_marked_as_far_as_the_screen_goes() {
    let text = format!("{}NEEDLE{}\n", "a".repeat(37), "b".repeat(30));
    let (mut view, _tmp) = viewing_text(&text, "edge.txt");
    search(&mut view, "NEEDLE");
    let rows = marks(&mut view, 1);
    assert_eq!(mask_of(&rows[0]), mask(&[(37, 40)]), "{rows:#?}");
}

#[test]
fn a_scrolled_line_marks_the_matches_where_the_text_moved() {
    let (mut view, _tmp) = viewing_text(&lines(), "wide.txt");
    search(&mut view, "NEEDLE");
    scroll_to(&mut view, 20);
    let rows = marks(&mut view, 1);
    assert_eq!(mask_of(&rows[0]), mask(&[(10, 16)]), "{rows:#?}");
    scroll_to(&mut view, 32);
    let rows = marks(&mut view, 1);
    assert_eq!(
        mask_of(&rows[0]),
        mask(&[(0, 4), (34, 40)]),
        "the first match is cut at the left edge, the second ends at the right: {rows:#?}"
    );
}

#[test]
fn lines_that_fit_do_not_move_with_the_scroll_of_the_wider_ones() {
    let (mut view, _tmp) = viewing_text(&lines(), "wide.txt");
    search(&mut view, "NEEDLE");
    scroll_to(&mut view, 20);
    let rows = marks(&mut view, 3);
    assert_eq!(
        mask_of(&rows[1]),
        mask(&[(4, 10)]),
        "a line exactly as wide as the screen stays: {rows:#?}"
    );
    assert_eq!(
        mask_of(&rows[2]),
        mask(&[(6, 12)]),
        "a short line stays: {rows:#?}"
    );
}

/// Five columns of unbreakable cells, wider than the screen, the first
/// of them frozen when the table scrolls.
const TABLE: &str = "\
| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |
";

fn table_marks(view: &mut EventLoop) -> Vec<String> {
    marks(view, 10)
        .into_iter()
        .filter(|row| row.contains("row"))
        .collect()
}

#[test]
fn the_frozen_column_keeps_its_marks_while_the_rest_scrolls() {
    let (mut view, _tmp) = viewing_text(TABLE, "table.md");
    search(&mut view, "row1");
    for offset in [0, 17] {
        scroll_to(&mut view, offset);
        let rows = table_marks(&mut view);
        assert_eq!(mask_of(&rows[0]), mask(&[(1, 5)]), "{offset}: {rows:#?}");
        assert_eq!(mask_of(&rows[1]), mask(&[]), "{offset}: {rows:#?}");
    }
}

#[test]
fn a_mark_in_a_scrolled_column_moves_with_the_text_and_hides_under_the_frozen_one() {
    let (mut view, _tmp) = viewing_text(TABLE, "table.md");
    search(&mut view, "b1-");
    for (offset, columns) in [
        (0, (17, 20)),
        (1, (16, 19)),
        (3, (16, 17)),
        (6, (0, 0)),
        (17, (0, 0)),
    ] {
        scroll_to(&mut view, offset);
        let rows = table_marks(&mut view);
        assert_eq!(mask_of(&rows[0]), mask(&[columns]), "{offset}: {rows:#?}");
    }
}

#[test]
fn n_after_escape_marks_the_matches_of_the_accepted_search() {
    let (mut view, _tmp) = viewing_text(&lines(), "wide.txt");
    chop(&mut view);
    search(&mut view, "NEEDLE");
    scroll_to(&mut view, 0);
    ok(&mut view, "nav.update", json!({"line": 1}));
    ok(&mut view, "search.clear", json!({}));
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "nothing like it"}),
    );
    key(&mut view, "esc");
    let rows = marks(&mut view, 3);
    assert_eq!(mask_of(&rows[2]), mask(&[]), "{rows:#?}");
    key(&mut view, "n");
    let rows = marks(&mut view, 3);
    assert_eq!(mask_of(&rows[0]), mask(&[(30, 36)]), "{rows:#?}");
    assert_eq!(mask_of(&rows[1]), mask(&[(4, 10)]), "{rows:#?}");
    assert_eq!(mask_of(&rows[2]), mask(&[(6, 12)]), "{rows:#?}");
}
