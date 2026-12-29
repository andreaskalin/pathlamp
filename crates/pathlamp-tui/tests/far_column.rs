//! With wrapping off, a row that is not cut in pieces (a code block, a
//! wide table) shows its text and its marks at any sideways scroll, past
//! column 65,535 too (release 5, blank-past-column-65535).
//!
//! The fault was a row drawn whole into a buffer at most 65,535 cells wide
//! before the columns shown were copied from it. A line is drawn from its
//! first column shown since sideways-reach-cost, so these are guards.

#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use std::cell::RefCell;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_theme::Style;
use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::test_runner::{Config, TestRunner};
use serde_json::{Value, json};
use whole_file::read_whole;

const WIDTH: usize = 40;

/// The column at which a buffer's row ends.
const BORDER: usize = u16::MAX as usize;

/// The screen row of the line, from 0: below the breadcrumbs bar and the
/// frame's top.
const ROW: usize = 2;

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

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job is a turn of its own, ahead of the command.
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// A viewer on `source` with the block that starts at source line `line`
/// not wrapped.
fn chopped(source: &str, line: usize, kind: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-far-column-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("long.md");
    std::fs::write(&path, source).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 8,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    // A line past column 65,535 may make a large file: its block is that
    // of the parsed document.
    read_whole(&mut view);
    ok(&mut view, "view.cursor", json!({ "line": line }));
    let wrap = ok(&mut view, "view.wrap", json!({ "enabled": false }));
    assert_eq!(wrap["kind"], kind, "the premise");
    view.draw().unwrap();
    (view, tmp)
}

fn code_block(line: &str) -> (EventLoop, tempfile::TempDir) {
    chopped(&format!("```\n{line}\n```\n"), 2, "code")
}

/// The number of every eight bytes, so that a row says where in the line
/// it is.
fn numbered(bytes: usize) -> String {
    (0..bytes / 8).map(|i| format!("{i:07} ")).collect()
}

fn hscroll(view: &mut EventLoop, offset: usize) -> usize {
    let at = ok(view, "view.hscroll", json!({ "offset": offset }));
    usize::try_from(at["offset"].as_u64().unwrap()).unwrap()
}

/// The text of screen row `y` with the view scrolled to `offset`.
fn row_at(view: &mut EventLoop, offset: usize, y: usize) -> String {
    assert_eq!(hscroll(view, offset), offset, "the premise");
    let screen = ok(view, "view.render", json!({}));
    screen["lines"][y].as_str().unwrap().to_owned()
}

/// The `WIDTH` characters of `cells` from `from`, as a row shows them.
fn slice(cells: &[char], from: usize) -> String {
    let shown: String = cells.iter().skip(from).take(WIDTH).collect();
    shown.trim_end().to_owned()
}

/// The sideways offsets that put each of the columns at the border at the
/// left edge, in the middle of the screen and at the right edge.
fn around_the_border() -> impl Iterator<Item = usize> {
    (BORDER - 1..=BORDER + 2).flat_map(|column| [column, column - 20, column - (WIDTH - 1)])
}

// Criterion 1: a code block with one line of 1 MB.

#[test]
fn a_code_block_shows_its_text_at_and_past_column_65535() {
    let line = numbered(1 << 20);
    let (mut view, _tmp) = code_block(&line);
    // The frame scrolls with the line.
    let cells: Vec<char> = format!("\u{2502} {line} \u{2502}").chars().collect();
    let end = cells.len() - WIDTH;
    let far = [70_000, cells.len() / 2, end - 1, end];
    // And back again.
    let back = [BORDER + 1, BORDER - 40, 1000, 0];
    for offset in around_the_border().chain(far).chain(back) {
        assert_eq!(
            row_at(&mut view, offset, ROW),
            slice(&cells, offset),
            "at {offset}"
        );
    }
}

/// Two wide characters and a tab, 16 columns in all, so that the columns
/// repeat whatever the tab stops of 4 or 8.
const UNIT: &str = "ab\u{6f22}\u{5b57}\tcdefg\u{6f22} ";

#[test]
fn wide_characters_and_tabs_across_column_65535_are_drawn_as_near_the_start() {
    let line = UNIT.repeat(5000);
    let (mut view, _tmp) = code_block(&line);
    let near: Vec<String> = (16..32).map(|at| row_at(&mut view, at, ROW)).collect();
    assert!(near[0].contains('\u{6f22}'), "the premise: {near:?}");
    // Every offset, so that each half of each wide character and each cell
    // of the tab is at both edges.
    for offset in (BORDER - 60..=BORDER + 20).chain((16..48).rev()) {
        assert_eq!(
            row_at(&mut view, offset, ROW),
            near[offset % 16],
            "at {offset}"
        );
    }
}

// Criterion 2: a table wider than that, with a frozen column.

#[test]
fn a_wide_table_with_a_frozen_column_shows_its_text_past_column_65535() {
    let line = numbered(1 << 18);
    let source = format!("| key | text |\n|---|---|\n| k1 | {line}|\n");
    let (mut view, _tmp) = chopped(&source, 3, "table");
    let y = (0..7)
        .find(|&y| row_at(&mut view, 0, y).contains("k1"))
        .unwrap();
    let first = row_at(&mut view, 0, y);
    // The first column and its borders stay.
    let frozen: String = first.chars().take_while(|&c| c != '0').collect();
    let frozen = frozen.trim_end();
    // The cell's padding, and no border right of the last column.
    let cells: Vec<char> = format!(" {} ", line.trim_end()).chars().collect();
    let beside = WIDTH - frozen.chars().count();
    let expected = |offset: usize| {
        let shown: String = cells.iter().skip(offset).take(beside).collect();
        format!("{frozen}{}", shown.trim_end())
    };
    assert_eq!(row_at(&mut view, 0, y), expected(0), "the premise");
    let end = hscroll(&mut view, usize::MAX);
    assert!(expected(end).ends_with("0032767"), "the premise: the end");
    let far = [70_000, end / 2, end, BORDER, 0];
    for offset in around_the_border().chain(far) {
        assert_eq!(
            row_at(&mut view, offset, y),
            expected(offset),
            "at {offset}"
        );
    }
}

#[test]
fn a_row_scrolled_to_any_place_shows_the_slice_of_its_text() {
    let line = numbered(1 << 18);
    let (view, _tmp) = code_block(&line);
    let view = RefCell::new(view);
    let cells: Vec<char> = format!("\u{2502} {line} \u{2502}").chars().collect();
    let config = Config {
        cases: 64,
        failure_persistence: None,
        ..Config::default()
    };
    TestRunner::new(config)
        .run(&(0..=cells.len() - WIDTH), |offset| {
            let shown = row_at(&mut view.borrow_mut(), offset, ROW);
            proptest::prop_assert_eq!(shown, slice(&cells, offset));
            Ok(())
        })
        .unwrap();
}

// Criterion 1, its marks: each on its text.

/// The styles of the cells of the line's row.
fn styles(view: &mut EventLoop) -> Vec<Style> {
    view.draw().unwrap();
    (0..40u16)
        .map(|x| view.front_end().style_at(x, 2).unwrap())
        .collect()
}

/// The columns of the screen whose style is not as in `before`.
fn changed(view: &mut EventLoop, before: &[Style]) -> Vec<usize> {
    let after = styles(view);
    (0..WIDTH).filter(|&x| after[x] != before[x]).collect()
}

/// Where the number 8192 starts, in the columns of the row and in the
/// bytes of the file: it is at column 65,538, the frame's two columns
/// before it.
const NUMBER: usize = 8192 * 8;
const SCROLLED: usize = NUMBER + 2 - 20;

#[test]
fn search_marks_past_column_65535_are_on_their_text() {
    let (mut view, _tmp) = code_block(&numbered(1 << 20));
    assert_eq!(hscroll(&mut view, SCROLLED), SCROLLED);
    let before = styles(&mut view);
    ok(&mut view, "prompt.open", json!({ "kind": "search" }));
    ok(
        &mut view,
        "prompt.edit",
        json!({ "action": "insert", "text": "0008192" }),
    );
    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(hscroll(&mut view, SCROLLED), SCROLLED);
    let marked = changed(&mut view, &before);
    assert_eq!(marked, (20..27).collect::<Vec<_>>());
    assert!(styles(&mut view)[20].reverse);
    assert!(row_at(&mut view, SCROLLED, ROW).contains("0008192"));
}

#[test]
fn a_selection_past_column_65535_is_on_its_text() {
    let (mut view, _tmp) = code_block(&numbered(1 << 20));
    assert_eq!(hscroll(&mut view, SCROLLED), SCROLLED);
    let before = styles(&mut view);
    // The line starts at byte 4 of the file.
    let range = json!({
        "start": { "offset": 4 + NUMBER },
        "end": { "offset": 4 + NUMBER + 7 },
    });
    ok(&mut view, "sel.set", json!({ "range": range }));
    assert_eq!(hscroll(&mut view, SCROLLED), SCROLLED);
    assert_eq!(changed(&mut view, &before), (20..27).collect::<Vec<_>>());
}

#[test]
fn the_column_cursor_past_column_65535_is_on_its_character() {
    let (mut view, _tmp) = code_block(&numbered(1 << 20));
    assert_eq!(hscroll(&mut view, SCROLLED), SCROLLED);
    let before = styles(&mut view);
    // The last digit of the number.
    ok(
        &mut view,
        "view.cursor",
        json!({ "line": 2, "col": NUMBER + 7 }),
    );
    assert_eq!(hscroll(&mut view, SCROLLED), SCROLLED);
    assert_eq!(changed(&mut view, &before), [26]);
}

#[test]
fn a_click_past_column_65535_is_on_the_character_shown() {
    let (mut view, _tmp) = code_block(&numbered(1 << 20));
    assert_eq!(hscroll(&mut view, SCROLLED), SCROLLED);
    // The mouse counts cells from 1.
    for x in [0, 20, 39] {
        let offset = source_offset(view.view_mut(), x + 1, 3);
        let column = SCROLLED + usize::from(x);
        assert_eq!(offset, Some(4 + column - 2), "cell {x}");
    }
}
