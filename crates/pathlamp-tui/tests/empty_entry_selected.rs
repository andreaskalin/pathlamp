//! A selection that begins, ends or passes over an empty entry of a list, or
//! an empty line of a file, has one marked cell on its row: what is seen is
//! what `y` copies.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

use empty_entry_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{ColorDepth, Overrides, detect};
use pathlamp_theme::{Style, Theme};
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;
use tempfile::TempDir;

/// Empty lines first, between two with text and last.
const FILE: &str = "\nalpha\n\nbeta\n\n";

/// The empty lines of [`FILE`].
const FILE_EMPTY: [usize; 3] = [1, 3, 5];

/// The empty lines of a code block's list of entries.
const BLOCK: &str = "```\n\nalpha\n\nbeta\n\n```\n";

/// The list of [`TEXT`] in a theme and a colour depth.
fn listed(theme: &str, depth: ColorDepth) -> (EventLoop, TempDir) {
    let (dir, path) = file("lines.txt", TEXT);
    let caps = detect(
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
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": FILTER, "mode": "regex" }),
    );
    view.draw().unwrap();
    (view, dir)
}

/// Every ordered pair of two of the lines or entries `1..=count`.
fn pairs(count: usize) -> impl Iterator<Item = (usize, usize)> {
    (1..=count).flat_map(move |a| (1..=count).filter(move |&b| b != a).map(move |b| (a, b)))
}

/// Asserts that each of `empty` that is between `a` and `b` has its one
/// marked cell, in column `col`.
fn assert_marked(
    view: &mut EventLoop,
    empty: &[usize],
    (a, b): (usize, usize),
    row: impl Fn(usize) -> u16,
    col: u16,
    what: &str,
) {
    for &entry in empty {
        if (a.min(b)..=a.max(b)).contains(&entry) {
            assert_eq!(
                reversed_on(view, row(entry), WIDTH),
                [col],
                "{what}: {a} to {b}, row of {entry}"
            );
        }
    }
}

/// A drag between the rows of each two entries, pressed in column `col`: in
/// column 1 an empty entry's link takes the focus, further right none does.
fn drags_of_the_list(col: u16, theme: &str, depth: ColorDepth) {
    for (a, b) in pairs(LINES.len()) {
        let (mut view, _dir) = listed(theme, depth);
        drag(&mut view, (col, row_of(a)), (col, row_of(b)));
        let what = format!("column {col} {theme} {depth:?}");
        assert_marked(&mut view, &EMPTY, (a, b), row_of, 1, &what);
    }
}

#[test]
fn a_drag_with_the_focus_on_the_entry_pressed_marks_the_empty_entries() {
    drags_of_the_list(1, "dark", ColorDepth::Rgb);
}

#[test]
fn a_drag_with_the_focus_elsewhere_marks_the_empty_entries() {
    drags_of_the_list(8, "dark", ColorDepth::Rgb);
}

#[test]
fn a_drag_marks_the_empty_entries_in_every_theme_and_without_colour() {
    for theme in ["dark", "light"] {
        for depth in [ColorDepth::Rgb, ColorDepth::None] {
            drags_of_the_list(1, theme, depth);
        }
    }
}

#[test]
fn a_range_set_by_command_marks_the_empty_entries_at_its_ends() {
    let (mut view, _dir) = list();
    step(&mut view, "next");
    // From the start of the first entry's line to the end of the fourth's.
    ok(
        &mut view,
        "sel.set",
        json!({ "range": { "start": { "line": 1 }, "end": { "line": 5 } } }),
    );
    assert_marked(&mut view, &EMPTY, (1, 4), row_of, 1, "sel.set");
}

#[test]
fn guard_v_with_j_and_k_marks_the_empty_entries() {
    for (a, b) in pairs(LINES.len()) {
        let (mut view, _dir) = list();
        go(&mut view, a);
        key(&mut view, "V");
        for _ in 0..a.abs_diff(b) {
            key(&mut view, if b > a { "j" } else { "k" });
        }
        assert_marked(&mut view, &EMPTY, (a, b), row_of, 1, "V");
    }
}

/// A drag between each two lines of a file shown from its top, `row` the
/// screen row of a line.
fn drags_of_a_file(name: &str, text: &str, empty: &[usize], count: usize, offset: usize) {
    let row = |line: usize| u16::try_from(line + offset).unwrap();
    for (a, b) in pairs(count) {
        let (mut view, _dir) = selecting(text, name, WIDTH, HEIGHT);
        let col = cell_of(&mut view, "alpha", 0).0;
        drag(&mut view, (col, row(a)), (col, row(b)));
        assert_marked(&mut view, empty, (a, b), row, col, name);
    }
}

#[test]
fn a_drag_marks_the_empty_lines_at_the_ends_of_a_selection_in_a_file() {
    drags_of_a_file("a.txt", FILE, &FILE_EMPTY, 5, 1);
}

#[test]
fn a_drag_marks_the_empty_lines_at_the_ends_in_a_code_block() {
    // The frame of the block is above the first line of it.
    drags_of_a_file("a.md", BLOCK, &[1, 3, 5], 5, 2);
}

#[test]
fn guard_the_focus_on_an_empty_entry_without_a_selection_looks_as_before() {
    let (mut view, _dir) = list();
    step(&mut view, "next");
    step(&mut view, "next");
    step(&mut view, "next");
    let focus = Style {
        bold: true,
        reverse: true,
        fg: Some(pathlamp_theme::Color::BrightBlue),
        ..Style::default()
    };
    assert_eq!(style(&mut view, 1, row_of(3)), focus);
}
