//! The edges of the mouse's mapping, each where one condition decides:
//!
//! * a history pane whose list is longer than its rows, scrolled to
//!   keep its cursor in the middle: a click selects the entry drawn on
//!   the clicked row;
//! * the columns of a line scrolled sideways, at every offset: a cell
//!   that shows a character of the source maps to that character, on
//!   both sides of the frozen column and of the area's edges, and a
//!   line that fits is not shifted;
//! * a gesture whose command asks for a full redraw gets one;
//! * a directory listing in the document area, which the wheel scrolls
//!   and whose entries are links a click follows.

mod mouse_common;

use std::path::PathBuf;

use mouse_common::*;
use pathlamp_tui::mouse::{Hit, hit};
use pathlamp_tui::{EventLoop, Size, Viewing};
use serde_json::json;

// ----- a history pane longer than its rows

/// The pane has 15 rows less the breadcrumbs, the status row and its
/// title: 12 rows of entries.
const BODY: usize = 12;

fn panes_size() -> Size {
    Size {
        width: 80,
        height: 15,
    }
}

/// A viewer that went through `count` files, `f01.txt` on, with the
/// history pane open and focused: the session is at the last entry and
/// so is the pane's cursor.
fn history_of(count: usize) -> (EventLoop, tempfile::TempDir) {
    let tmp = workdir();
    let paths: Vec<PathBuf> = (1..=count)
        .map(|n| {
            let path = tmp.path().join(format!("f{n:02}.txt"));
            std::fs::write(&path, format!("file {n}\n")).unwrap();
            path
        })
        .collect();
    let mut view = viewing_path(&paths[0], panes_size(), true);
    for path in &paths[1..] {
        ok(&mut view, "nav.goto", json!({"path": path}));
    }
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    (view, tmp)
}

/// Where the history pane's cursor is: `pane.move` by no entries.
fn history_cursor(view: &mut EventLoop) -> usize {
    let moved = ok(view, "pane.move", json!({"direction": "next", "count": 0}));
    usize::try_from(moved["index"].as_u64().unwrap()).unwrap()
}

/// The number in the file name the pane draws on screen row `row`.
fn listed_on(view: &mut EventLoop, row: u16) -> usize {
    let text = screen(view)[usize::from(row) - 1].clone();
    let pane: String = text.chars().take(31).collect();
    let name = pane.trim().trim_start_matches('*');
    assert!(name.starts_with('f'), "row {row} lists an entry: {pane:?}");
    name[1..3].parse().unwrap()
}

/// Clicks the pane's body row `body` (0 is the row below the title) and
/// returns the entry the cursor is then on, having checked that it is
/// the entry that was drawn there.
fn click_body_row(view: &mut EventLoop, body: usize) -> usize {
    let row = u16::try_from(body).unwrap() + 3;
    let drawn = listed_on(view, row);
    click(view, 5, row);
    let index = history_cursor(view);
    assert_eq!(index + 1, drawn, "the entry drawn on body row {body}");
    index
}

#[test]
fn a_click_on_the_first_a_middle_and_the_last_row_of_a_scrolled_history_pane_selects_what_is_drawn_there()
 {
    // 20 entries, the cursor on the last: the pane shows the last 12.
    for (body, entry) in [(0, 8), (5, 13), (BODY - 1, 19)] {
        let (mut view, _tmp) = history_of(20);
        assert_eq!(history_cursor(&mut view), 19);
        assert_eq!(click_body_row(&mut view, body), entry, "body row {body}");
        assert_eq!(current(&mut view), "f20.txt", "nothing was opened");
    }
}

#[test]
fn a_history_pane_scrolled_to_keep_its_cursor_in_the_middle_maps_rows_from_its_first_listed_entry()
{
    // The cursor on entry 10 of 20: six rows above it, so the list
    // starts at entry 4, neither at the top nor at the end.
    for (body, entry) in [(0, 4), (6, 10), (BODY - 1, 15)] {
        let (mut view, _tmp) = history_of(20);
        ok(&mut view, "pane.move", json!({"index": 10}));
        assert_eq!(listed_on(&mut view, 3), 5, "the list starts at entry 4");
        assert_eq!(click_body_row(&mut view, body), entry, "body row {body}");
    }
    // A click re-centres the list on the entry clicked: the next click
    // maps from the new first entry.
    let (mut view, _tmp) = history_of(20);
    assert_eq!(click_body_row(&mut view, 0), 8);
    assert_eq!(listed_on(&mut view, 3), 3, "entry 8 is in the middle now");
    assert_eq!(click_body_row(&mut view, 0), 2);
}

#[test]
fn a_history_exactly_as_long_as_the_pane_is_listed_from_its_first_entry() {
    for (body, entry) in [(0, 0), (6, 6), (BODY - 1, BODY - 1)] {
        let (mut view, _tmp) = history_of(BODY);
        assert_eq!(history_cursor(&mut view), BODY - 1);
        assert_eq!(click_body_row(&mut view, body), entry, "body row {body}");
    }
    // One more entry than rows, the cursor on the last: one row is
    // scrolled out.
    let (mut view, _tmp) = history_of(BODY + 1);
    assert_eq!(click_body_row(&mut view, 0), 1);
    let (mut view, _tmp) = history_of(BODY + 1);
    assert_eq!(click_body_row(&mut view, BODY - 1), BODY);
}

#[test]
fn a_history_shorter_than_the_pane_has_no_entry_below_its_last() {
    let (mut view, _tmp) = history_of(3);
    assert_eq!(click_body_row(&mut view, 0), 0);
    let before = history_cursor(&mut view);
    click(&mut view, 5, 3 + 3);
    click(&mut view, 5, 14);
    assert_eq!(history_cursor(&mut view), before, "no entry, no move");
}

// ----- the columns of a line scrolled sideways

/// A paragraph that fits, a table far wider than the screen whose
/// first column is frozen when it scrolls, and a line of text again.
/// Every character that is not a blank or a frame is a letter, a digit
/// or a dash of the source, and no two cells hold the same word.
const WIDE: &str = "\
short words

| name-aaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |

tail
";

const WIDE_SIZE: Size = Size {
    width: 40,
    height: 12,
};

fn wide(hscroll: u64) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = viewing_file("wide.md", WIDE, WIDE_SIZE, true);
    ok(&mut view, "view.hscroll", json!({"count": hscroll}));
    assert_eq!(info(&mut view)["hscroll"], hscroll);
    (view, tmp)
}

fn is_source_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

/// Checks every cell of the document rows against the screen: a cell
/// that draws a character of the source maps to an offset holding that
/// character, and a cell with an offset draws the character there.
/// Returns how many cells had an offset.
fn cells_agree_with_the_screen(view: &mut EventLoop, text: &str) -> usize {
    let rows = screen(view);
    let mut mapped = 0;
    for (y, drawn) in rows.iter().enumerate().take(rows.len() - 1).skip(1) {
        let drawn: Vec<char> = drawn.chars().collect();
        for x in 0..WIDE_SIZE.width {
            let on_screen = drawn.get(usize::from(x)).copied().unwrap_or(' ');
            let (col, row) = (x + 1, u16::try_from(y).unwrap() + 1);
            let offset = match hit(view.view_mut(), col, row) {
                Hit::Document(Some(cell)) => cell.offset,
                Hit::Document(None) => None,
                other => panic!("({col}, {row}) is {other:?}"),
            };
            match offset {
                Some(offset) => {
                    mapped += 1;
                    let in_source = text[offset..].chars().next().unwrap();
                    if is_source_char(on_screen) || is_source_char(in_source) {
                        assert_eq!(
                            in_source, on_screen,
                            "({col}, {row}) maps to offset {offset}: {rows:#?}"
                        );
                    }
                }
                None => assert!(
                    !is_source_char(on_screen),
                    "({col}, {row}) draws {on_screen:?} and maps to nothing: {rows:#?}"
                ),
            }
        }
    }
    mapped
}

#[test]
fn at_every_horizontal_offset_each_cell_maps_to_the_character_it_draws() {
    let most = {
        let (mut view, _tmp) = wide(0);
        ok(&mut view, "view.hscroll", json!({"count": 10_000}));
        info(&mut view)["hscroll"].as_u64().unwrap()
    };
    assert!(most > 30, "the table is far wider than the screen: {most}");
    for hscroll in 0..=most {
        let (mut view, _tmp) = wide(hscroll);
        let mapped = cells_agree_with_the_screen(&mut view, WIDE);
        assert!(mapped > 60, "offset {hscroll}: {mapped} cells mapped");
    }
}

/// The screen column, from 0, of the first cell right of the frozen
/// first column in a table row, and the frozen column's width.
fn frozen_edge(view: &mut EventLoop) -> (u16, u16) {
    let (col, row) = cell_of(view, "row1-aaaa", 0);
    let drawn: Vec<char> = screen(view)[usize::from(row) - 1].chars().collect();
    let name_end = usize::from(col) - 1 + "row1-aaaa".len();
    let separator = (name_end..drawn.len())
        .find(|&x| drawn[x] == '│')
        .expect("the frozen column ends in a separator");
    (u16::try_from(separator).unwrap() + 1, row)
}

#[test]
fn the_last_frozen_column_stays_and_the_first_column_after_it_is_the_first_scrolled_one() {
    // With no offset: what the columns around the edge of the frozen
    // region show, as offsets.
    let (mut still, _tmp) = wide(0);
    let (edge, row) = frozen_edge(&mut still);
    let at = |view: &mut EventLoop, x: u16| match hit(view.view_mut(), x + 1, row) {
        Hit::Document(Some(cell)) => cell.offset,
        other => panic!("column {x} is {other:?}"),
    };
    let unscrolled: Vec<Option<usize>> = (0..WIDE_SIZE.width).map(|x| at(&mut still, x)).collect();
    let name = WIDE.find("row1-aaaa").unwrap();
    assert_eq!(unscrolled[1], Some(name), "the first column of the area");
    assert_eq!(unscrolled[0], None, "the blank before the name");

    for hscroll in [1u16, 2, edge, edge + 3] {
        let (mut view, _tmp) = wide(u64::from(hscroll));
        assert_eq!(
            frozen_edge(&mut view),
            (edge, row),
            "the frozen column stays"
        );
        for x in 0..edge {
            assert_eq!(
                at(&mut view, x),
                unscrolled[usize::from(x)],
                "offset {hscroll}: frozen column {x} shows what it showed"
            );
        }
        // The first column right of the frozen region shows what was
        // `hscroll` columns further right, and so does the last column
        // of the area.
        for x in [edge, edge + 1, WIDE_SIZE.width - 1] {
            let (shown, source) = (at(&mut view, x), usize::from(x + hscroll));
            let expected = {
                let (mut far, _tmp) = viewing_file(
                    "wide.md",
                    WIDE,
                    Size {
                        width: 200,
                        height: 12,
                    },
                    true,
                );
                match hit(far.view_mut(), x + hscroll + 1, row) {
                    Hit::Document(Some(cell)) => cell.offset,
                    other => panic!("{other:?}"),
                }
            };
            assert_eq!(
                shown, expected,
                "offset {hscroll}: column {x} shows column {source}"
            );
        }
    }
}

#[test]
fn a_line_that_fits_is_not_shifted_while_a_wider_one_is_scrolled() {
    let (mut view, _tmp) = wide(7);
    let (col, row) = cell_of(&mut view, "short words", 0);
    assert_eq!(col, 1, "the paragraph is drawn from the left edge");
    for (x, expected) in (0u16..).zip(WIDE.find("short words").unwrap()..).take(11) {
        match hit(view.view_mut(), x + 1, row) {
            Hit::Document(Some(cell)) => assert_eq!(cell.offset, Some(expected), "column {x}"),
            other => panic!("{other:?}"),
        }
    }
    let (col, row) = cell_of(&mut view, "tail", 0);
    match hit(view.view_mut(), col + 3, row) {
        Hit::Document(Some(cell)) => {
            assert_eq!(cell.offset, Some(WIDE.find("tail").unwrap() + 3));
        }
        other => panic!("{other:?}"),
    }
}

/// A table whose rows are exactly as wide as the screen it is shown on,
/// below one that is wider: the wider one scrolls, this one does not.
#[test]
fn a_line_exactly_as_wide_as_the_area_is_not_shifted_while_a_wider_one_is_scrolled() {
    let text = "\
| name-aaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |

| k | v |
|---|---|
| fit-key | fit-value |
";
    let (_tmp, path) = file("fit.md", text);
    // How wide the narrow table's rows are, on a screen with room.
    let mut roomy = viewing_path(
        &path,
        Size {
            width: 200,
            height: 14,
        },
        true,
    );
    let (_, row) = cell_of(&mut roomy, "fit-key", 0);
    let width = u16::try_from(screen(&mut roomy)[usize::from(row) - 1].chars().count()).unwrap();
    // The row's text ends in a blank the screen trims: its line is one
    // column wider than what is read back.
    let size = Size {
        width: width + 1,
        height: 14,
    };
    for hscroll in [0u64, 1, 5] {
        let mut view = viewing_path(&path, size, true);
        ok(&mut view, "view.hscroll", json!({"count": hscroll}));
        assert_eq!(
            info(&mut view)["hscroll"],
            hscroll,
            "the wide table scrolls"
        );
        let (col, row) = cell_of(&mut view, "fit-value", 0);
        for skip in [0u16, 4, 8] {
            match hit(view.view_mut(), col + skip, row) {
                Hit::Document(Some(cell)) => assert_eq!(
                    cell.offset,
                    Some(text.find("fit-value").unwrap() + usize::from(skip)),
                    "offset {hscroll}, {skip} into the word"
                ),
                other => panic!("{other:?}"),
            }
        }
    }
}

// ----- a full redraw a gesture's command asked for

#[test]
fn a_gesture_whose_command_asks_for_a_full_redraw_gets_one_and_another_gets_none() {
    let text: String = (1..=80).map(|n| format!("line {n}\n")).collect();
    let (_tmp, path) = file("long.txt", &text);
    let size = Size {
        width: 40,
        height: 20,
    };
    let last_was_full = |view: &EventLoop| view.front_end().redraws().last().unwrap().full;

    let mut view = viewing_path(&path, size, true);
    wheel(&mut view, true, 5, 5);
    assert!(!last_was_full(&view), "a wheel tick draws what changed");

    // `view.redraw` run on the session between turns leaves its request
    // for the next command to find: here the one a click runs.
    let redraws = view.front_end().redraws().len();
    view.session_mut()
        .dispatch("view.redraw", json!({}))
        .unwrap();
    click(&mut view, 5, 8);
    assert_eq!(view.front_end().redraws().len(), redraws + 1);
    assert!(last_was_full(&view), "the click's frame is a full one");

    // And when the first of a gesture's two commands finds it: a click
    // in the document while the pane has the focus is `pane.focus` and
    // then `view.cursor`.
    let mut view = viewing_path(&path, size, true);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    view.session_mut()
        .dispatch("view.redraw", json!({}))
        .unwrap();
    click(&mut view, 38, 8);
    assert_eq!(focus(&mut view), "document");
    assert!(last_was_full(&view), "the first command's request is kept");
}

// ----- a directory listing in the document area

/// A directory of 40 files, opened as the document: no pane.
fn listing() -> (EventLoop, tempfile::TempDir) {
    let tmp = workdir();
    for n in 1..=40 {
        std::fs::write(tmp.path().join(format!("n{n:02}.md")), "# x\n").unwrap();
    }
    let view = viewing_path(
        &std::fs::canonicalize(tmp.path()).unwrap(),
        Size {
            width: 60,
            height: 15,
        },
        true,
    );
    (view, tmp)
}

#[test]
fn a_wheel_tick_over_a_directory_listing_in_the_document_area_scrolls_it_as_j_does() {
    let (mut view, _tmp) = listing();
    let (mut keyed, _tmp) = listing();
    assert_eq!(focus(&mut view), "document");
    // The first two ticks walk the cursor to the scroll margin.
    for _ in 0..2 {
        wheel(&mut view, true, 10, 6);
        key(&mut keyed, "j");
    }
    let before = (top(&mut view), cursor(&mut view));

    wheel(&mut view, true, 10, 6);
    key(&mut keyed, "j");

    assert_eq!(top(&mut view), before.0 + 1, "it scrolled a line");
    assert_eq!(
        (top(&mut view), cursor(&mut view)),
        (top(&mut keyed), cursor(&mut keyed))
    );
    wheel(&mut view, false, 10, 6);
    assert_eq!(top(&mut view), before.0);
}

#[test]
fn a_click_on_an_entry_of_a_directory_listing_in_the_document_area_follows_it_as_the_link_it_is() {
    // In the document area an entry of a listing is a link, and a click
    // on a link follows it. (In the directory pane a click selects.)
    let (mut view, _tmp) = listing();
    let (col, row) = cell_of(&mut view, "n07.md", 2);
    match hit(view.view_mut(), col, row) {
        Hit::Document(Some(cell)) => {
            assert!(cell.link.is_some(), "{cell:?}");
            assert_eq!(cell.source_line, usize::from(row) - 1);
        }
        other => panic!("{other:?}"),
    }

    click(&mut view, col, row);

    assert_eq!(current(&mut view), "n07.md");
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(
        ok(&mut view, "doc.info", json!({}))["kind"],
        "directory",
        "one step back is the listing"
    );
}
