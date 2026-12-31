//! `/^$` goes to the empty lines in the viewer (release 2,
//! search-finds-empty-lines): a row that shows an empty line of the source
//! has one marked cell, in its first text column.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use search_pattern_common::*;
use serde_json::json;

const WIDTH: u16 = 30;
const HEIGHT: u16 = 14;

/// Lines 2, 4 and 5 are empty. Line 6 ends the text.
const TEXT: &str = "top\n\nmid\n\n\nend\n";

/// The cells the rows of `lines` of [`TEXT`] are marked in.
fn marks_of(view: &mut pathlamp_tui::EventLoop, lines: &[u16]) -> Vec<Cell> {
    let (col, row) = cell_of(view, "top", 0);
    lines.iter().map(|line| (col, row + line - 1)).collect()
}

/// The reversed cells of the document rows; not those of the row above the
/// status line, where a message is shown.
fn marks(view: &pathlamp_tui::EventLoop) -> Vec<Cell> {
    let mut cells = highlight(view, WIDTH, HEIGHT);
    cells.retain(|cell| cell.1 < HEIGHT - 1);
    cells
}

/// `/pattern` and `enter`.
fn search(view: &mut pathlamp_tui::EventLoop, pattern: &str) {
    key(view, "/");
    typed(view, pattern);
    key(view, "enter");
}

/// The cursor is on line `line` of the source, shown unwrapped from the
/// top, and its row is marked.
fn assert_on(view: &mut pathlamp_tui::EventLoop, wanted: u64) {
    assert_eq!(line(view), wanted);
    assert_eq!(cursor(view), wanted);
}

#[test]
fn caret_dollar_at_the_prompt_goes_over_the_empty_lines() {
    for end in ["\n", "\r\n"] {
        let (mut view, _dir) = selecting(&TEXT.replace('\n', end), "a.txt", WIDTH, HEIGHT);
        let all = marks_of(&mut view, &[2, 4, 5]);

        key(&mut view, "/");
        typed(&mut view, "^$");
        assert_eq!(marks(&view), all, "while typed {end:?}");
        key(&mut view, "enter");

        assert!(prompt_is_closed(&mut view));
        assert_on(&mut view, 2);
        assert_eq!(marks(&view), all, "{end:?}");
        for wanted in [4, 5, 2, 4] {
            key(&mut view, "n");
            assert_on(&mut view, wanted);
            assert_eq!(marks(&view), all, "{end:?}");
        }
        for wanted in [2, 5, 4] {
            key(&mut view, "N");
            assert_on(&mut view, wanted);
        }
    }
}

#[test]
fn a_count_goes_that_many_empty_lines_on() {
    let (mut view, _dir) = selecting(TEXT, "a.txt", WIDTH, HEIGHT);
    search(&mut view, "^$");

    for (keys, wanted) in [(["2", "n"], 5), (["2", "n"], 4), (["2", "N"], 5)] {
        for k in keys {
            key(&mut view, k);
        }
        assert_on(&mut view, wanted);
    }
}

#[test]
fn a_pattern_of_blanks_marks_the_empty_lines_and_the_blank_ones() {
    let (mut view, _dir) = selecting("top\n\n   \nend\n", "a.txt", WIDTH, HEIGHT);
    let (col, row) = cell_of(&mut view, "top", 0);

    search(&mut view, r"^\s*$");

    assert_on(&mut view, 2);
    let mut wanted = vec![(col, row + 1)];
    wanted.extend((0..3).map(|by| (col + by, row + 2)));
    assert_eq!(marks(&view), wanted);
    key(&mut view, "n");
    assert_on(&mut view, 3);
    key(&mut view, "n");
    assert_on(&mut view, 2);
}

#[test]
fn esc_clears_the_marks_and_n_brings_them_back() {
    let (mut view, _dir) = selecting(TEXT, "a.txt", WIDTH, HEIGHT);
    let all = marks_of(&mut view, &[2, 4, 5]);
    search(&mut view, "^$");
    assert_eq!(marks(&view), all);

    key(&mut view, "esc");
    // What is left is the cell of the cursor line, on an empty line.
    assert_eq!(marks(&view), marks_of(&mut view, &[2]));
    key(&mut view, "n");

    assert_on(&mut view, 4);
    assert_eq!(marks(&view), all);
}

#[test]
fn the_marked_cell_is_after_the_line_numbers() {
    let (mut view, _dir) = selecting(TEXT, "a.txt", WIDTH, HEIGHT);
    let plain = cell_of(&mut view, "top", 0).0;
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.line_numbers", "value": true }),
    );
    let all = marks_of(&mut view, &[2, 4, 5]);
    assert!(all[0].0 > plain);

    search(&mut view, "^$");

    assert_on(&mut view, 2);
    assert_eq!(marks(&view), all);
}

#[test]
fn the_row_of_an_empty_line_is_marked_under_a_long_line_wrapped_or_not() {
    let text = format!("top\n{}\n\nend\n", "x".repeat(70));
    for (wrap, sideways) in [(true, 0), (false, 0), (false, 10)] {
        let (mut view, _dir) = selecting(&text, "a.txt", WIDTH, HEIGHT);
        ok(
            &mut view,
            "config.set",
            json!({ "name": "view.wrap", "value": wrap }),
        );
        let (col, _) = cell_of(&mut view, "top", 0);

        search(&mut view, "^$");
        if sideways > 0 {
            ok(&mut view, "view.hscroll", json!({ "offset": sideways }));
        }

        assert_eq!(line(&mut view), 3, "wrap {wrap}");
        // The row of the line after it, counted from 0: that of the empty
        // line counted from 1.
        let rows = screen(&mut view);
        let after = if sideways > 0 {
            // `end` is scrolled out too: each line has one row.
            4
        } else {
            rows.iter().position(|r| r.trim_end() == "end").unwrap()
        };
        let row = u16::try_from(after).unwrap();
        assert_eq!(
            marks(&view),
            [(col, row)],
            "wrap {wrap}, {sideways}: {rows:#?}"
        );
    }
}

#[test]
fn an_empty_line_off_the_screen_is_scrolled_to_and_marked() {
    let text: String = (1..=60)
        .map(|n| match n {
            40 => "\n".to_owned(),
            _ => format!("row {n}\n"),
        })
        .collect();
    let (mut view, _dir) = selecting(&text, "a.txt", WIDTH, HEIGHT);
    let (col, _) = cell_of(&mut view, "row 1", 0);

    search(&mut view, "^$");

    assert_eq!(line(&mut view), 40);
    let (_, after) = cell_of(&mut view, "row 41", 0);
    assert_eq!(marks(&view), [(col, after - 1)]);
}

/// The rows of a code block show its source lines.
#[test]
fn an_empty_line_of_a_code_block_is_marked_in_rendered_markdown() {
    let text = "intro\n\n```\naaa\n\nbbb\n```\n";
    let (mut view, _dir) = selecting(text, "a.md", WIDTH, HEIGHT);
    let (col, row) = cell_of(&mut view, "aaa", 0);

    search(&mut view, "^$");
    key(&mut view, "n");

    assert_eq!(line(&mut view), 5);
    let found = marks(&view);
    let in_block: Vec<Cell> = found
        .iter()
        .copied()
        .filter(|cell| cell.1 >= row - 1)
        .collect();
    assert_eq!(in_block, [(col, row + 1)], "{:#?}", screen(&mut view));
}

/// The blank lines between blocks have no row of their own, or share one.
#[test]
fn every_blank_line_between_blocks_is_counted_and_stepped_to() {
    let text = "# Title\n\nalpha\n\nbeta\n\n\ngamma\n";
    let (mut view, _dir) = selecting(text, "a.md", WIDTH, HEIGHT);

    search(&mut view, "^$");

    assert_eq!(matched(&mut view), [2, 4, 6, 7]);
    assert_eq!(line(&mut view), 2);
    for wanted in [4, 6, 7, 2, 4] {
        key(&mut view, "n");
        assert_eq!(line(&mut view), wanted);
    }
    for wanted in [2, 7, 6, 4] {
        key(&mut view, "N");
        assert_eq!(line(&mut view), wanted);
    }
    key(&mut view, "esc");
    // What is left is the cell of the cursor line, on line 4.
    assert_eq!(marks(&view), [(1, 5)]);
}
