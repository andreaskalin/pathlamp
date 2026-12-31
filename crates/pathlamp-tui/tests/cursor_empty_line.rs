//! The cursor line on a row that draws no text has one reversed cell,
//! where the text of the line would start: the bold of the cursor line is
//! not seen on a blank cell.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

use empty_entry_common::{TEXT, filtered, go, reversed_on};
use mouse_select_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_theme::{Style, Theme};
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 16;

/// A file with an empty line, the empty line and the word of a line with
/// text whose first column the mark is in.
struct Case {
    name: &'static str,
    text: &'static str,
    empty: u64,
    word: &'static str,
}

const CASES: [Case; 6] = [
    Case {
        name: "a.rs",
        text: "fn alpha() {}\n\nfn beta() {}\n",
        empty: 2,
        word: "fn alpha",
    },
    Case {
        name: "a.txt",
        text: "alpha\n\nbeta\n",
        empty: 2,
        word: "alpha",
    },
    Case {
        name: "a.md",
        text: "alpha\n\nbeta\n",
        empty: 2,
        word: "alpha",
    },
    Case {
        name: "code.md",
        text: "```\nalpha\n\nbeta\n```\n",
        empty: 3,
        word: "alpha",
    },
    Case {
        name: "quote.md",
        text: "> alpha\n>\n> beta\n",
        empty: 2,
        word: "alpha",
    },
    Case {
        name: "title.md",
        text: "alpha\n\n\n## Beta\n",
        empty: 2,
        word: "alpha",
    },
];

fn viewer(name: &str, text: &str, depth: ColorDepth, theme: &str) -> (EventLoop, TempDir) {
    let (dir, path) = file(name, text);
    let caps: Caps = detect(
        &|_| None,
        &Overrides {
            color: Some(depth),
            synchronized_output: Some(false),
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps;
    let mut session = Session::with_extensions(&[pathlamp_tui::register, stand_in_clip_copy]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.view_mut().set_theme(Theme::builtin(theme).unwrap());
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, dir)
}

fn plain(name: &str, text: &str) -> (EventLoop, TempDir) {
    viewer(name, text, ColorDepth::Rgb, "dark")
}

fn jump(view: &mut EventLoop, line: u64) {
    ok(
        view,
        "view.goto",
        json!({ "target": "line", "value": line }),
    );
}

/// The screen row, from 1, of the cursor line.
fn cursor_row(view: &mut EventLoop) -> u16 {
    let index = ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    let top = ok(view, "view.info", json!({}))["top"].as_u64().unwrap();
    u16::try_from(index - top + 2).unwrap()
}

/// The reversed columns of the cursor line.
fn marked(view: &mut EventLoop) -> Vec<u16> {
    let row = cursor_row(view);
    reversed_on(view, row, WIDTH)
}

/// The reversed columns of every document row.
fn all_marked(view: &mut EventLoop) -> Vec<(u16, u16)> {
    (2..HEIGHT)
        .flat_map(|row| {
            let cols = reversed_on(view, row, WIDTH);
            cols.into_iter().map(move |col| (col, row))
        })
        .collect()
}

#[test]
fn a_jump_to_an_empty_line_marks_one_cell_of_its_row() {
    for case in &CASES {
        for numbered in [false, true] {
            for theme in ["dark", "light"] {
                for depth in [ColorDepth::Rgb, ColorDepth::None] {
                    let (mut view, _dir) = viewer(case.name, case.text, depth, theme);
                    ok(
                        &mut view,
                        "config.set",
                        json!({ "name": "view.line_numbers", "value": numbered }),
                    );
                    jump(&mut view, case.empty);
                    let col = cell_of(&mut view, case.word, 0).0;
                    let row = cursor_row(&mut view);
                    assert_eq!(
                        all_marked(&mut view),
                        [(col, row)],
                        "{} numbered={numbered} {theme} {depth:?}",
                        case.name
                    );
                }
            }
        }
    }
}

#[test]
fn a_typed_line_number_and_a_mark_mark_the_empty_line() {
    let (mut view, _dir) = plain("a.txt", "alpha\n\nbeta\n");
    for keys in ["2", "G"] {
        key(&mut view, keys);
    }
    assert_eq!(marked(&mut view), [1], "typed");
    ok(&mut view, "mark.set", json!({ "name": "a" }));
    jump(&mut view, 1);
    ok(&mut view, "mark.jump", json!({ "name": "a" }));
    assert_eq!(marked(&mut view), [1], "a mark");
}

#[test]
fn an_empty_line_a_search_went_to_stays_marked_once_the_search_is_cleared() {
    let (mut view, _dir) = plain("a.txt", "alpha\n\nbeta\n");
    ok(
        &mut view,
        "search.start",
        json!({ "pattern": "^$", "mode": "regex" }),
    );
    ok(&mut view, "search.accept", json!({}));
    ok(&mut view, "search.clear", json!({}));
    assert_eq!(cursor_row(&mut view), 3);
    assert_eq!(marked(&mut view), [1]);
}

#[test]
fn an_empty_entry_of_a_list_marks_the_line_it_opens_and_its_own_row() {
    let (mut view, _dir) = filtered(TEXT, "^[a-z]*$", WIDTH, HEIGHT);
    go(&mut view, 3);
    assert_eq!(marked(&mut view), [1], "the entry");
    key(&mut view, "enter");
    assert_eq!(marked(&mut view), [1], "the line");
}

#[test]
fn the_mark_goes_with_the_cursor_line() {
    let (mut view, _dir) = plain("a.txt", "alpha\n\n\nbeta\n");
    jump(&mut view, 2);
    assert_eq!(all_marked(&mut view), [(1, 3)]);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    assert_eq!(all_marked(&mut view), [(1, 4)]);
    ok(&mut view, "view.cursor", json!({ "line": 1 }));
    assert_eq!(all_marked(&mut view), []);
}

#[test]
fn guard_a_line_with_text_is_bold_and_not_reversed() {
    let (mut view, _dir) = plain("a.txt", "alpha\n\nbeta\n");
    jump(&mut view, 3);
    assert_eq!(all_marked(&mut view), []);
    let bold = Style {
        bold: true,
        ..Style::default()
    };
    assert_eq!(view.front_end().style_at(0, 3), Some(bold));
}

#[test]
fn guard_a_theme_without_a_cursor_line_marks_nothing() {
    let (mut view, _dir) = plain("a.txt", "alpha\n\nbeta\n");
    view.view_mut()
        .set_theme(Theme::from_toml("[classes.\"cursor.line\"]\n").unwrap());
    jump(&mut view, 2);
    assert_eq!(all_marked(&mut view), []);
}

#[test]
fn guard_the_cursor_mode_draws_its_own_cell_alone() {
    let (mut view, _dir) = plain("a.txt", "alpha\n\nbeta\n");
    jump(&mut view, 2);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    assert_eq!(all_marked(&mut view), [(1, 3)]);
    let reverse = Style {
        reverse: true,
        ..Style::default()
    };
    assert_eq!(view.front_end().style_at(0, 2), Some(reverse));
}

#[test]
fn guard_with_a_selection_only_the_selection_has_cells() {
    let text = format!("alpha\n{}", "\n".repeat(60));
    let (mut view, _dir) = plain("a.txt", &text);
    drag(&mut view, (1, 2), (3, 2));
    assert_eq!(selected(&mut view).as_deref(), Some("alp"));
    for _ in 0..4 {
        wheel(&mut view, true, 1, 3);
    }
    // The view's own cursor went with the wheel, onto an empty row that is
    // not selected.
    assert_eq!(all_marked(&mut view), []);
}

#[test]
fn guard_the_text_of_the_screen_and_of_a_copy_is_the_same() {
    let (mut view, _dir) = plain("a.md", "alpha\n\nbeta\n");
    let before = screen(&mut view);
    jump(&mut view, 2);
    let after = screen(&mut view);
    assert_eq!(after[..after.len() - 1], before[..before.len() - 1]);
    let copy: Result<Value, Value> = dispatch(&mut view, "sel.yank", json!({ "target": "line" }));
    assert!(copy.is_ok(), "{copy:?}");
    assert_eq!(copied(), [""]);
}

#[test]
fn a_row_that_draws_only_a_list_marker_gets_no_cell() {
    for (marker, text) in [("•", "- a\n-\n- b\n"), ("2.", "1. a\n2.\n3. b\n")] {
        let (mut view, _dir) = plain("a.md", text);
        jump(&mut view, 2);
        let row = cursor_row(&mut view);
        let drawn = screen(&mut view)[usize::from(row) - 1].trim().to_owned();
        assert_eq!(drawn, marker, "the premise");
        assert_eq!(all_marked(&mut view), [], "{marker}");
    }
}
