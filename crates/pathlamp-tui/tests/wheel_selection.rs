//! The wheel scrolls the text and leaves the selection: what is marked stays
//! marked, whether it is on the screen or not.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
/// Ten rows of document between the breadcrumbs and the status line.
const HEIGHT: u16 = 12;

/// 120 lines, `line 001 alpha` and on.
fn text() -> String {
    (1..=120)
        .map(|line| format!("line {line:03} alpha\n"))
        .collect()
}

fn viewer() -> (EventLoop, TempDir) {
    selecting(&text(), "log.txt", WIDTH, HEIGHT)
}

/// The rows of the document area as text.
fn document_rows(view: &mut EventLoop) -> Vec<String> {
    let mut rows = screen(view);
    rows.remove(0);
    rows.pop();
    rows
}

fn sel_get(view: &mut EventLoop) -> Value {
    ok(view, "sel.get", json!({}))
}

fn cursor(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

fn top(view: &mut EventLoop) -> u64 {
    info(view)["top"].as_u64().unwrap()
}

fn ticks(view: &mut EventLoop, down: bool, count: usize) {
    for _ in 0..count {
        wheel(view, down, 10, 5);
    }
}

// Far enough from the top that a wheel tick scrolls at once: the cursor of a
// view without a selection is inside the scroll margin.
fn by_lines(view: &mut EventLoop) {
    ok(view, "view.cursor", json!({ "line": 5 }));
    ok(view, "sel.start", json!({ "mode": "line" }));
    ok(view, "view.cursor", json!({ "line": 6 }));
}

fn by_characters(view: &mut EventLoop) {
    ok(view, "view.cursor", json!({ "line": 5, "col": 1 }));
    ok(view, "sel.start", json!({ "mode": "char" }));
    ok(view, "view.cursor", json!({ "line": 5, "col": 4 }));
}

fn by_drag(view: &mut EventLoop) {
    let from = cell_of(view, "003", 0);
    let to = cell_of(view, "004", 2);
    drag(view, from, to);
}

type Way = (&'static str, fn(&mut EventLoop));

const WAYS: [Way; 3] = [("V", by_lines), ("v", by_characters), ("drag", by_drag)];

#[test]
fn the_wheel_scrolls_the_text_and_leaves_the_selection() {
    for (name, select) in WAYS {
        let (mut view, _dir) = viewer();
        let (mut twin, _twin_dir) = viewer();
        select(&mut view);
        let marked = sel_get(&mut view);
        let line = cursor(&mut view)["line"].clone();
        ok(&mut twin, "view.cursor", json!({ "line": line }));

        // Up as far as down, to the first line and no further: there the
        // cursor of a view without a selection takes ticks for itself.
        for (down, count) in [(true, 40), (false, 40), (true, 3)] {
            for tick in 0..count {
                ticks(&mut view, down, 1);
                ticks(&mut twin, down, 1);

                assert_eq!(sel_get(&mut view), marked, "{name} {down} {tick}");
                assert_eq!(top(&mut view), top(&mut twin), "{name} {down} {tick}");
                assert_eq!(
                    document_rows(&mut view),
                    document_rows(&mut twin),
                    "{name} {down} {tick}"
                );
            }
        }
    }
}

#[test]
fn the_cursor_of_the_mode_stays_at_its_place_in_the_text() {
    for (name, select) in &WAYS[..2] {
        let (mut view, _dir) = viewer();
        select(&mut view);
        let at = cursor(&mut view);

        ticks(&mut view, true, 40);

        assert_eq!(cursor(&mut view), at, "{name}");
        assert_eq!(info(&mut view)["cursor"], at["line"], "{name}");
        // Nothing of it is drawn on the screen it has left.
        assert_eq!(highlight(&view, WIDTH, HEIGHT), [], "{name}");

        ticks(&mut view, false, 40);

        assert_eq!(cursor(&mut view), at, "{name}");
        assert_ne!(highlight(&view, WIDTH, HEIGHT), [], "{name}");
    }
}

#[test]
fn j_moves_one_row_from_where_the_cursor_was_and_shows_it() {
    for (name, select) in &WAYS[..2] {
        let (mut view, _dir) = viewer();
        let (mut twin, _twin_dir) = viewer();
        select(&mut view);
        select(&mut twin);

        ticks(&mut view, true, 40);
        key(&mut view, "j");
        key(&mut twin, "j");

        assert_eq!(cursor(&mut view), cursor(&mut twin), "{name}");
        assert_eq!(sel_get(&mut view), sel_get(&mut twin), "{name}");
        let shown = format!("line {:03}", cursor(&mut view)["line"].as_u64().unwrap());
        assert!(
            document_rows(&mut view)
                .iter()
                .any(|row| row.contains(&shown)),
            "{name}: {:#?}",
            screen(&mut view)
        );
    }
}

#[test]
fn y_copies_what_was_marked_though_it_is_off_the_screen() {
    for (name, select) in WAYS {
        let (mut view, _dir) = viewer();
        let (mut twin, _twin_dir) = viewer();
        select(&mut twin);
        key(&mut twin, "y");
        let marked = copied();
        assert_eq!(marked.len(), 1, "{name}");

        select(&mut view);
        ticks(&mut view, true, 40);
        key(&mut view, "y");

        // The list of copies is the two viewers'.
        assert_eq!(copied(), [marked[0].clone(), marked[0].clone()], "{name}");
    }
}

#[test]
fn a_selection_in_the_record_view_is_left_too() {
    let mut table = String::from("| name | age |\n|---|---|\n");
    table.extend((0..30).map(|row| format!("| n{row:02} | {row} |\n")));
    let (mut view, _dir) = selecting(&table, "t.md", WIDTH, HEIGHT);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    ok(&mut view, "view.record", json!({ "enabled": true }));
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    let marked = sel_get(&mut view);
    let shown = screen(&mut view);

    ticks(&mut view, true, 3);

    assert_eq!(sel_get(&mut view), marked);
    assert_eq!(screen(&mut view), shown);
}

/// The cursor line is one of the lines shown.
fn cursor_is_shown(view: &mut EventLoop) -> bool {
    let shown = format!("line {:03}", cursor(view)["line"].as_u64().unwrap());
    document_rows(view).iter().any(|row| row.contains(&shown))
}

#[test]
fn keys_that_scroll_go_on_from_the_screen_and_leave_the_cursor_behind() {
    for (name, select) in &WAYS[..2] {
        for chord in ["ctrl-d", "ctrl-u", "ctrl-f", "ctrl-b", "pgdn"] {
            let (mut view, _dir) = viewer();
            select(&mut view);
            let (marked, at) = (sel_get(&mut view), cursor(&mut view));
            ticks(&mut view, true, 60);
            let before = top(&mut view);

            key(&mut view, chord);

            assert_ne!(top(&mut view), before, "{name} {chord}");
            assert!(top(&mut view).abs_diff(before) <= 10, "{name} {chord}");
            assert_eq!(sel_get(&mut view), marked, "{name} {chord}");
            assert_eq!(cursor(&mut view), at, "{name} {chord}");
        }
    }
}

#[test]
fn a_key_that_changes_the_selection_brings_the_view_back_to_the_cursor() {
    for (name, select) in &WAYS[..2] {
        for chord in ["esc", "v", "V"] {
            let (mut view, _dir) = viewer();
            select(&mut view);
            ticks(&mut view, true, 40);
            assert!(!cursor_is_shown(&mut view), "{name}");

            key(&mut view, chord);

            assert!(
                cursor_is_shown(&mut view),
                "{name} {chord}: {:#?}",
                screen(&mut view)
            );
        }
    }
}

#[test]
fn leaving_the_mode_brings_the_view_back_to_the_cursor() {
    for (method, params) in [
        ("view.column", json!({ "enabled": false })),
        ("pane.focus", json!({ "name": "toc" })),
    ] {
        let (mut view, _dir) = viewer();
        by_lines(&mut view);
        ticks(&mut view, true, 40);
        if method == "pane.focus" {
            ok(&mut view, "pane.open", json!({ "name": "toc" }));
        }

        ok(&mut view, method, params);

        assert!(
            cursor_is_shown(&mut view),
            "{method}: {:#?}",
            screen(&mut view)
        );
    }
}

/// A click ends the selection and puts the cursor where it was made, so the
/// view has nowhere to go back to.
#[test]
fn a_click_while_the_cursor_is_off_the_screen_moves_no_text() {
    for (name, select) in WAYS {
        // On a line, and past the last column of one.
        for col in [8, 39] {
            let (mut view, _dir) = viewer();
            focus_lost(&mut view);
            select(&mut view);
            ticks(&mut view, true, 40);
            let (before, rows) = (top(&mut view), document_rows(&mut view));

            click(&mut view, col, 5);

            assert_eq!(selected(&mut view), None, "{name} {col}");
            assert_eq!(top(&mut view), before, "{name} {col}");
            assert_eq!(document_rows(&mut view), rows, "{name} {col}");
            assert!(cursor_is_shown(&mut view), "{name} {col}");
        }
    }
}

/// So does one on the row of the status line, where nothing is.
#[test]
fn a_click_beside_the_text_while_the_cursor_is_off_the_screen_moves_no_text() {
    let (mut view, _dir) = viewer();
    focus_lost(&mut view);
    by_lines(&mut view);
    ticks(&mut view, true, 40);
    let before = top(&mut view);

    click(&mut view, 8, HEIGHT);

    assert_eq!(selected(&mut view), None);
    assert_eq!(top(&mut view), before);
}
