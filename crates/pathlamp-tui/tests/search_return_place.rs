//! Escape from a search, and one more typed character, after the
//! document was laid out again while the prompt was open
//! (search-return-place, release 2): in the cursor mode, with a search
//! prompt open and text typed, line numbers toggled, a resize that
//! changes the width and a reload with lines added above each lay the
//! document out again. Escape then puts the cursor back on the text the
//! search began at, on the row of the screen it stood on; one more
//! character typed goes on from the text the search began at, and the
//! cursor and the screen are as they would be had the layout changed
//! before the prompt was opened (`docs/configuration.md`, "Files that
//! change"). Change marks arriving are in `search_return_place_marks.rs`.
//!
//! Every test compares with a viewer that has the same layout change
//! and no prompt: the place the reader holds over a new layout
//! (`relayout-keeps-place`).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const WIDTH: u16 = 30;
const HEIGHT: u16 = 12;

/// A source line of 57 characters: two rows at 30 columns, three at 27
/// (line numbers on) and at 22 (a narrower screen).
fn long(tag: &str) -> String {
    format!("{tag} aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk\n")
}

/// `above` long lines, then three long lines (the cursor is on the
/// third of them, at its character 56, which is on the second row of the
/// line at 30 columns and on the third row of the line when it is laid
/// out narrower), then `plain 4` to `plain 40`, `zebra target`, and four
/// more plain lines.
fn text(above: usize) -> String {
    let mut text = String::new();
    for n in 1..=above {
        text.push_str(&long(&format!("A{n}")));
    }
    for n in 1..=3 {
        text.push_str(&long(&format!("L{n}")));
    }
    for n in 4..=40 {
        text.push_str(&format!("plain {n}\n"));
    }
    text.push_str("zebra target\n");
    for n in 42..=45 {
        text.push_str(&format!("plain {n}\n"));
    }
    text
}

/// The cursor's character in the long line it starts on.
const COL: usize = 56;

/// The text the cursor was on when the search began: line 3, character
/// 56, on the second row of its line.
const START: Pos = (3, COL);

fn doc() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(&text(0), "doc.txt", WIDTH, HEIGHT);
    assert_eq!(place(&mut view, START.0, START.1), START);
    (view, tmp)
}

/// What the reader sees: where the cursor stands, the cell it is drawn
/// in (none when it is off the screen), the rows of the screen and the
/// top.
#[derive(Debug, PartialEq)]
struct Seen {
    at: Pos,
    cell: Option<Cell>,
    rows: Vec<String>,
    top: u64,
}

fn seen(view: &mut EventLoop, width: u16) -> Seen {
    let at = here(view);
    let mut rows: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    // Not the status row: it names the temporary directory and a message.
    rows.pop();
    Seen {
        at,
        cell: highlight(view, width, HEIGHT).first().copied(),
        rows,
        top: ok(view, "view.info", json!({}))["top"].as_u64().unwrap(),
    }
}

fn type_in(view: &mut EventLoop, pattern: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": pattern }),
    );
}

/// A layout change, the width it leaves, and the text the cursor is on
/// afterwards.
struct Change {
    apply: fn(&mut EventLoop),
    width: u16,
    at: Pos,
}

fn line_numbers(view: &mut EventLoop) {
    ok(
        view,
        "config.set",
        json!({ "name": "view.line_numbers", "value": true }),
    );
}

fn narrower(view: &mut EventLoop) {
    ok(
        view,
        "view.resize",
        json!({ "width": 22, "height": HEIGHT }),
    );
}

/// Three long lines are added above the cursor's line, and the file is
/// read again.
fn lines_added_above(view: &mut EventLoop) {
    let path = ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::write(&path, text(3)).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

const LINE_NUMBERS: Change = Change {
    apply: line_numbers,
    width: WIDTH,
    at: START,
};
const RESIZE: Change = Change {
    apply: narrower,
    width: 22,
    at: START,
};
const RELOAD: Change = Change {
    apply: lines_added_above,
    width: WIDTH,
    at: (6, COL),
};

/// The control: the same change with no prompt. The wrapping did
/// change, and the cursor is on the same text.
fn control(change: &Change) -> Seen {
    let (mut view, _tmp) = doc();
    let before = seen(&mut view, WIDTH);
    (change.apply)(&mut view);
    let after = seen(&mut view, change.width);
    assert_eq!(after.at, change.at, "the cursor's text is kept: {after:?}");
    assert_ne!(
        after.top, before.top,
        "the layout rows above the cursor changed"
    );
    assert_eq!(
        after.cell.expect("the cursor is on the screen").1,
        before.cell.expect("the cursor is on the screen").1,
        "the layout keeps the cursor's row of the screen"
    );
    after
}

/// Escape, with `typed` in the prompt when the layout changed: the
/// cursor is on the text it began at and in the cell it was drawn in,
/// the top where it follows from that.
fn escape(change: &Change, typed: &str) {
    let wanted = control(change);
    let (mut view, _tmp) = doc();
    let before = seen(&mut view, WIDTH);
    key(&mut view, "/");
    type_in(&mut view, typed);
    (change.apply)(&mut view);
    key(&mut view, "esc");
    let after = seen(&mut view, change.width);
    assert_eq!(after.at, wanted.at, "the text the search began at");
    assert_eq!(after.cell, wanted.cell, "the cell of the cursor");
    assert_eq!(after.top, wanted.top, "the top");
    assert_eq!(after.rows, wanted.rows, "the screen");
    assert_eq!(
        after.cell.map(|cell| cell.1),
        before.cell.map(|cell| cell.1),
        "the same row of the screen as before the prompt"
    );
}

/// One more character typed: `prefix` was typed when the layout
/// changed, and `rest` is typed after. The cursor, the screen and the
/// top are as when the prompt is opened after the change, and all of
/// `prefix` and `rest` typed.
fn typed(change: &Change, prefix: &str, rest: &str) {
    let wanted = {
        let (mut view, _tmp) = doc();
        (change.apply)(&mut view);
        let shown = seen(&mut view, change.width);
        key(&mut view, "/");
        type_in(&mut view, &format!("{prefix}{rest}"));
        let wanted = seen(&mut view, change.width);
        assert_ne!(wanted.top, shown.top, "the fixture: the match scrolls");
        wanted
    };
    let (mut view, _tmp) = doc();
    key(&mut view, "/");
    type_in(&mut view, prefix);
    (change.apply)(&mut view);
    // A key, as the reader types it: it clears the message of a reload,
    // as the key that opens the prompt does above.
    key(&mut view, rest);
    let after = seen(&mut view, change.width);
    assert_eq!(after.at, wanted.at, "the cursor, as if laid out first");
    assert_eq!(after.top, wanted.top, "the top");
    assert_eq!(after.cell, wanted.cell, "the cell of the cursor");
    assert_eq!(after.rows, wanted.rows, "the screen");
}

// ---- Escape --------------------------------------------------------------

#[test]
fn escape_after_line_numbers_were_toggled_goes_back_to_the_text_and_its_row() {
    escape(&LINE_NUMBERS, "zebra");
}

#[test]
fn escape_after_line_numbers_were_toggled_with_nothing_found_goes_back_too() {
    escape(&LINE_NUMBERS, "qqqq");
}

#[test]
fn escape_after_a_resize_that_changes_the_width_goes_back_to_the_text_and_its_row() {
    escape(&RESIZE, "zebra");
}

#[test]
fn escape_after_a_resize_with_nothing_found_goes_back_too() {
    escape(&RESIZE, "qqqq");
}

#[test]
fn escape_after_a_reload_with_lines_added_above_goes_back_to_the_text_and_its_row() {
    escape(&RELOAD, "zebra");
}

#[test]
fn escape_after_a_reload_with_nothing_found_goes_back_too() {
    escape(&RELOAD, "qqqq");
}

// ---- one more typed character ---------------------------------------------

#[test]
fn a_character_typed_after_line_numbers_were_toggled_goes_on_from_the_text_it_began_at() {
    typed(&LINE_NUMBERS, "zebr", "a");
}

#[test]
fn a_character_typed_after_a_reload_with_lines_added_above_goes_on_from_the_text_it_began_at() {
    typed(&RELOAD, "zebr", "a");
}

#[test]
fn a_nearer_match_typed_after_line_numbers_were_toggled_goes_on_from_the_text_it_began_at() {
    typed(&LINE_NUMBERS, "plain 1", "2");
}

#[test]
fn a_nearer_match_typed_after_a_resize_goes_on_from_the_text_it_began_at() {
    typed(&RESIZE, "plain 1", "2");
}

#[test]
fn a_nearer_match_typed_after_a_reload_with_lines_added_above_goes_on_from_the_text_it_began_at() {
    typed(&RELOAD, "plain 1", "2");
}
#[test]
fn a_character_typed_after_a_resize_goes_on_from_the_text_it_began_at() {
    typed(&RESIZE, "zebr", "a");
}
