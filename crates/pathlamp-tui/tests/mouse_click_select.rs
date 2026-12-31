//! A double click selects the word under it and a triple click the
//! row it is on (P48), with `sel.set`, as a drag selects; the row as one
//! made by lines, which is copied as the whole source lines, the last one's
//! end left out. The terminal layer
//! delivers every click as it is; the client counts them from the times
//! of its clock, which these tests move with `Client::advance_clock`
//! rather than by sleeping. The first click does what a click does; the
//! second and third come on top of it.

mod mouse_common;
mod mouse_select_common;

use std::time::Duration;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

const WORDS: &str = "alpha beta, gamma_1 delta\n日本語 x\nsecond line here\n";
const WRAPPED: &str = "one two three four five six seven eight nine ten eleven twelve\nafter\n";
const CODE: &str = "Intro.\n\n```rust\nfn main() {\n    let x = 1;\n}\n```\n\nAfter.\n";

fn apart(view: &mut EventLoop, by: Duration) {
    view.front_end_mut().advance_clock(by);
}

/// Two clicks on one cell, a tenth of the interval apart.
fn double(view: &mut EventLoop, at: Cell) {
    click(view, at.0, at.1);
    apart(view, MULTI_CLICK_INTERVAL / 10);
    click(view, at.0, at.1);
}

fn triple(view: &mut EventLoop, at: Cell) {
    double(view, at);
    apart(view, MULTI_CLICK_INTERVAL / 10);
    click(view, at.0, at.1);
}

fn words() -> (EventLoop, tempfile::TempDir) {
    selecting_wide(WORDS, "doc.txt")
}

#[test]
fn a_double_click_in_the_middle_of_a_word_selects_the_word() {
    let (mut view, _tmp) = words();
    let at = cell_of(&mut view, "gamma_1", 3);

    double(&mut view, at);

    assert_eq!(selected(&mut view).as_deref(), Some("gamma_1"));
}

#[test]
fn a_double_click_on_the_first_and_on_the_last_character_of_a_word_selects_it() {
    let (mut view, _tmp) = words();
    let first = cell_of(&mut view, "alpha", 0);
    double(&mut view, first);
    assert_eq!(selected(&mut view).as_deref(), Some("alpha"));

    apart(&mut view, MULTI_CLICK_INTERVAL * 2);
    click(&mut view, 1, 1);
    let last = cell_of(&mut view, "delta", 4);
    apart(&mut view, MULTI_CLICK_INTERVAL * 2);
    double(&mut view, last);
    assert_eq!(selected(&mut view).as_deref(), Some("delta"));
}

#[test]
fn a_double_click_on_either_cell_of_a_wide_character_selects_the_word_of_wide_characters() {
    let (mut view, _tmp) = words();
    let (col, row) = cell_of(&mut view, "日本語", 0);
    for at in [(col + 2, row), (col + 3, row)] {
        apart(&mut view, MULTI_CLICK_INTERVAL * 2);
        if selected(&mut view).is_some() {
            click(&mut view, 1, 1);
        }
        apart(&mut view, MULTI_CLICK_INTERVAL * 2);
        double(&mut view, at);
        assert_eq!(selected(&mut view).as_deref(), Some("日本語"), "{at:?}");
    }
}

#[test]
fn a_triple_click_on_a_line_wider_than_the_view_selects_all_of_its_one_row() {
    // With `view.wrap` false (`-S`) a line of a text file is one row,
    // scrolled sideways, not wrapped.
    let (mut view, _tmp) = selecting(WRAPPED, "doc.txt", 24, 14);
    ok(
        &mut view,
        "config.set",
        json!({"name": "view.wrap", "value": false}),
    );
    assert_eq!(screen(&mut view)[2], "after");
    let at = cell_of(&mut view, "five", 1);

    triple(&mut view, at);

    let line = WRAPPED.lines().next().unwrap();
    assert_eq!(selected(&mut view).as_deref(), Some(line));
    assert_eq!(sel_range(&mut view), Some((0, line.len())));
}

/// Three source lines drawn joined, as three rows at 20 columns.
const JOINED: &str = "aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh iiii\n\nlast\n";

fn joined() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(JOINED, "para.md", 20, 12);
    let rows = screen(&mut view);
    assert_eq!(rows[1], "aaaa bbbb cccc dddd");
    assert_eq!(rows[2], "eeee ffff gggg hhhh");
    assert_eq!(rows[3], "iiii");
    (view, tmp)
}

#[test]
fn a_triple_click_in_a_joined_paragraph_selects_the_row_clicked_and_no_more() {
    let at = |needle: &str| JOINED.find(needle).unwrap();
    let (mut view, _tmp) = joined();
    let cell = cell_of(&mut view, "ffff", 1);
    triple(&mut view, cell);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("eeee ffff gggg\nhhhh"),
        "the second row: the end of one source line and the start of the next"
    );
    assert_eq!(sel_range(&mut view), Some((at("eeee"), at("hhhh") + 4)));
    assert_eq!(
        highlight(&view, 20, 12),
        (1..=19).map(|x| (x, 3)).collect::<Vec<_>>(),
        "the row and nothing else"
    );

    let (mut view, _tmp) = joined();
    let cell = cell_of(&mut view, "bbbb", 0);
    triple(&mut view, cell);
    assert_eq!(selected(&mut view).as_deref(), Some("aaaa bbbb cccc\ndddd"));

    let (mut view, _tmp) = joined();
    let cell = cell_of(&mut view, "iiii", 2);
    triple(&mut view, cell);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("iiii"),
        "the last row, without the line end, as a line is"
    );
}

#[test]
fn a_triple_click_on_a_wrapped_code_line_selects_the_row_clicked() {
    let doc = "```\nlet alpha = beta + gamma + delta;\nx\n```\n";
    let (mut view, _tmp) = selecting(doc, "code.md", 20, 12);
    ok(&mut view, "view.cursor", json!({"line": 2}));
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    let rows = screen(&mut view);
    assert_eq!(rows[2], "│ let alpha = beta │", "{rows:?}");
    assert_eq!(rows[3], "│  + gamma + delta │", "{rows:?}");
    assert_eq!(rows[4], "│ ;                │", "{rows:?}");

    for (needle, row) in [
        ("gamma", " + gamma + delta"),
        ("alpha", "let alpha = beta"),
        (";", ";"),
    ] {
        click(&mut view, 1, 1);
        apart(&mut view, MULTI_CLICK_INTERVAL * 2);
        let cell = cell_of(&mut view, needle, 0);
        triple(&mut view, cell);
        assert_eq!(selected(&mut view).as_deref(), Some(row), "{needle}");
        apart(&mut view, MULTI_CLICK_INTERVAL * 2);
        click(&mut view, cell.0, cell.1);
    }
}

#[test]
fn a_triple_click_on_a_table_row_selects_the_row_of_the_source() {
    let doc = "| aa | bb |\n|---|---|\n| cc | dd |\n";
    let (mut view, _tmp) = selecting(doc, "t.md", 40, 12);
    let cell = cell_of(&mut view, "dd", 0);
    triple(&mut view, cell);
    assert_eq!(selected(&mut view).as_deref(), Some("| cc | dd |"));

    let (mut view, _tmp) = selecting(doc, "t.md", 40, 12);
    let cell = cell_of(&mut view, "aa", 0);
    triple(&mut view, cell);
    assert_eq!(selected(&mut view).as_deref(), Some("| aa | bb |"));
}

#[test]
fn a_triple_click_in_the_cursor_mode_selects_the_row_and_puts_the_cursor_at_its_end() {
    let (mut view, _tmp) = joined();
    ok(&mut view, "view.column", json!({"enabled": true}));
    let cell = cell_of(&mut view, "ffff", 1);
    triple(&mut view, cell);
    assert_eq!(selected(&mut view).as_deref(), Some("eeee ffff gggg\nhhhh"));
    let cursor = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(
        (cursor["line"].clone(), cursor["col"].clone()),
        (json!(3), json!(4))
    );
    assert_eq!(cursor["index"], 1, "the last h of the row");
}

#[test]
fn a_triple_click_on_a_line_of_a_code_block_selects_the_line_of_the_source() {
    let (mut view, _tmp) = selecting(CODE, "doc.md", 40, 16);
    let at = cell_of(&mut view, "let x", 1);

    triple(&mut view, at);

    assert_eq!(selected(&mut view).as_deref(), Some("    let x = 1;"));
}

#[test]
fn a_triple_click_leaves_the_double_click_s_selection_until_the_next_click_ends_it() {
    let (mut view, _tmp) = words();
    focus_lost(&mut view);
    let at = cell_of(&mut view, "alpha", 1);
    triple(&mut view, at);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("alpha beta, gamma_1 delta")
    );

    apart(&mut view, MULTI_CLICK_INTERVAL / 10);
    click(&mut view, at.0, at.1);

    assert_eq!(selected(&mut view), None);
}

#[test]
fn two_clicks_further_apart_than_the_interval_are_two_clicks() {
    let (mut view, _tmp) = words();
    let at = cell_of(&mut view, "gamma_1", 3);

    click(&mut view, at.0, at.1);
    apart(&mut view, MULTI_CLICK_INTERVAL + Duration::from_millis(1));
    click(&mut view, at.0, at.1);

    assert_eq!(selected(&mut view), None);
}

#[test]
fn the_interval_is_counted_from_the_click_before_not_from_the_first() {
    let (mut view, _tmp) = words();
    let at = cell_of(&mut view, "gamma_1", 3);
    let step = MULTI_CLICK_INTERVAL * 3 / 4;

    click(&mut view, at.0, at.1);
    apart(&mut view, step);
    click(&mut view, at.0, at.1);
    assert_eq!(selected(&mut view).as_deref(), Some("gamma_1"));
    apart(&mut view, step);
    click(&mut view, at.0, at.1);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("alpha beta, gamma_1 delta")
    );
}

#[test]
fn two_clicks_on_different_cells_are_two_clicks() {
    let (mut view, _tmp) = words();
    let at = cell_of(&mut view, "gamma_1", 3);

    click(&mut view, at.0, at.1);
    apart(&mut view, MULTI_CLICK_INTERVAL / 10);
    click(&mut view, at.0 + 1, at.1);

    assert_eq!(selected(&mut view), None);
}

#[test]
fn a_double_click_on_punctuation_or_a_space_selects_that_character() {
    let (mut view, _tmp) = words();
    let comma = cell_of(&mut view, ",", 0);
    double(&mut view, comma);
    assert_eq!(selected(&mut view).as_deref(), Some(","));
}

#[test]
fn a_double_click_on_a_space_selects_the_space() {
    let (mut view, _tmp) = words();
    let space = cell_of(&mut view, "alpha ", 5);

    double(&mut view, space);

    assert_eq!(selected(&mut view).as_deref(), Some(" "));
}

#[test]
fn a_double_click_on_a_gutter_selects_nothing_and_changes_nothing() {
    let (mut view, _tmp) = words();
    toggle(&mut view, "view.line_numbers");
    let at = cell_of(&mut view, "second", 3);
    click(&mut view, at.0, at.1);
    let cursor_before = cursor(&mut view);
    apart(&mut view, MULTI_CLICK_INTERVAL * 2);

    double(&mut view, (1, at.1 - 1));

    assert_eq!(selected(&mut view), None);
    assert_ne!(cursor(&mut view), cursor_before);
    let moved = cursor(&mut view);
    apart(&mut view, MULTI_CLICK_INTERVAL * 2);
    click(&mut view, 1, at.1 - 1);
    apart(&mut view, MULTI_CLICK_INTERVAL / 10);
    click(&mut view, 1, at.1 - 1);
    assert_eq!(cursor(&mut view), moved);
    assert_eq!(selected(&mut view), None);
}

#[test]
fn a_double_click_below_the_last_line_selects_nothing() {
    let (mut view, _tmp) = words();

    double(&mut view, (3, 10));

    assert_eq!(selected(&mut view), None);
}

#[test]
fn a_double_click_on_the_frame_of_a_code_block_selects_nothing() {
    let (mut view, _tmp) = selecting(CODE, "doc.md", 40, 16);
    let at = cell_of(&mut view, "fn main", 0);

    double(&mut view, (at.0, at.1 - 1));

    assert_eq!(selected(&mut view), None);
}

#[test]
fn with_copy_on_select_a_double_and_a_triple_click_copy_what_they_select() {
    let (mut view, _tmp) = words();
    copy_on_select(&mut view, true);
    let at = cell_of(&mut view, "gamma_1", 3);

    double(&mut view, at);
    assert_eq!(copied(), ["gamma_1"]);
    assert_eq!(selected(&mut view).as_deref(), Some("gamma_1"));

    apart(&mut view, MULTI_CLICK_INTERVAL / 10);
    click(&mut view, at.0, at.1);
    // Without the line end: pasted into a shell, a command must not run.
    assert_eq!(copied(), ["gamma_1", "alpha beta, gamma_1 delta"]);
}

#[test]
fn without_copy_on_select_a_double_and_a_triple_click_copy_nothing() {
    let (mut view, _tmp) = words();
    let at = cell_of(&mut view, "gamma_1", 3);

    triple(&mut view, at);

    assert!(selected(&mut view).is_some());
    assert!(copied().is_empty(), "{:?}", copied());
}

#[test]
fn a_double_click_on_a_link_follows_it_once_and_selects_nothing_in_the_new_document() {
    let (mut view, _tmp) = selecting("see [the other](other.md) now\n", "doc.md", 60, 14);
    let at = cell_of(&mut view, "other", 1);
    let first = ok(&mut view, "session.info", json!({}));

    double(&mut view, at);

    let now = ok(&mut view, "session.info", json!({}));
    assert_ne!(now["location"]["path"], first["location"]["path"]);
    assert!(
        now["location"]["path"]
            .as_str()
            .unwrap()
            .ends_with("other.md")
    );
    assert_eq!(selected(&mut view), None);
    let history = ok(&mut view, "nav.history", json!({}));
    assert_eq!(history["entries"].as_array().map(Vec::len), Some(2));
}
