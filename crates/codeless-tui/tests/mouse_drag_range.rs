//! `codeless_tui::mouse::drag_range`: the source range a drag between
//! two cells selects, as a pure function of the view. Cells are 1-based,
//! as the terminal counts.
//!
//! The range is the characters from the one under the lower of the two
//! cells' offsets to the one under the higher, both included; a cell
//! that shows nothing of the source stands for the nearest position of
//! its row, and a cell outside the document area for the nearest cell
//! in it. A drag that does not start in the document area has no range.

mod mouse_common;

use codeless_tui::mouse::{Hit, drag_range, hit, source_offset};
use codeless_tui::{EventLoop, Size, Viewing};
use mouse_common::*;
use serde_json::json;
use unicode_segmentation::UnicodeSegmentation;

const DOC: &str = "\
# Title 日本

Some words e\u{301}x before the [link text that wraps across rows](other.md) and more.

| a | b |
|---|---|
| 日本語 | x |

```text
fn main() {
    let x = 1;
}
```

end
";

const LINES: &str = "alpha\nbeta\n\ngamma\ndelta\n";

fn viewer(text: &str, name: &str, width: u16, height: u16) -> (EventLoop, tempfile::TempDir) {
    viewing_file(name, text, Size { width, height }, true)
}

fn range(view: &mut EventLoop, from: (u16, u16), to: (u16, u16)) -> Option<(usize, usize)> {
    drag_range(view.view_mut(), from, to).map(|range| (range.start, range.end))
}

fn text<'a>(source: &'a str, view: &mut EventLoop, from: (u16, u16), to: (u16, u16)) -> &'a str {
    let (start, end) = range(view, from, to).expect("a range");
    &source[start..end]
}

/// The cluster at `offset`: where it starts and where it ends.
fn cluster(text: &str, offset: usize) -> (usize, usize) {
    text.grapheme_indices(true)
        .map(|(i, g)| (i, i + g.len()))
        .find(|&(_, end)| end > offset)
        .unwrap()
}

#[test]
fn two_cells_that_show_source_give_the_characters_at_both_included_in_either_direction() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", 40, 24);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.code_line_numbers"}),
    );
    let mut mapped = Vec::new();
    for row in 1..=24 {
        for col in 1..=40 {
            if let Some(offset) = source_offset(view.view_mut(), col, row) {
                assert!(matches!(
                    hit(view.view_mut(), col, row),
                    Hit::Document(Some(_))
                ));
                mapped.push(((col, row), offset));
            }
        }
    }
    assert!(mapped.len() > 100, "{}", mapped.len());
    // Every seventh pair is enough to cross every kind of block.
    for (i, &(from, a)) in mapped.iter().enumerate() {
        for &(to, b) in mapped.iter().skip(i % 7).step_by(7) {
            let wanted = (cluster(DOC, a.min(b)).0, cluster(DOC, a.max(b)).1);
            assert_eq!(range(&mut view, from, to), Some(wanted), "{from:?} {to:?}");
        }
    }
}

#[test]
fn one_cell_is_the_one_character_it_shows() {
    let (mut view, _tmp) = viewer(LINES, "doc.txt", 40, 12);
    let at = cell_of(&mut view, "beta", 1);
    assert_eq!(text(LINES, &mut view, at, at), "e");
}

#[test]
fn a_drag_that_starts_outside_the_document_area_has_no_range() {
    let (mut view, _tmp) = viewer(LINES, "doc.txt", 80, 12);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    let doc = (1..=80)
        .find(|&col| matches!(hit(view.view_mut(), col, 3), Hit::Document(_)))
        .unwrap();
    let to = (doc + 2, 3);
    assert!(range(&mut view, (doc, 3), to).is_some());
    for from in [
        (doc + 2, 1),
        (doc + 2, 12),
        (doc - 1, 3),
        (3, 3),
        (0, 3),
        (doc + 2, 0),
        (81, 3),
        (doc + 2, 13),
        (u16::MAX, u16::MAX),
    ] {
        assert_eq!(range(&mut view, from, to), None, "{from:?}");
    }
}

#[test]
fn a_gutter_cell_is_the_first_character_of_its_row_and_space_after_the_text_the_last() {
    let (mut view, _tmp) = viewer(LINES, "doc.txt", 40, 12);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.line_numbers"}),
    );
    let (col, row) = cell_of(&mut view, "beta", 0);
    assert!(col > 1, "the fixture draws a gutter");
    assert_eq!(text(LINES, &mut view, (1, row), (1, row)), "b");
    assert_eq!(text(LINES, &mut view, (col - 1, row), (col - 1, row)), "b");
    assert_eq!(text(LINES, &mut view, (col + 4, row), (col + 4, row)), "a");
    assert_eq!(text(LINES, &mut view, (40, row), (40, row)), "a");
    assert_eq!(text(LINES, &mut view, (40, row), (1, row)), "beta");
}

#[test]
fn a_row_that_shows_an_empty_line_is_that_line() {
    let (mut view, _tmp) = viewer(LINES, "doc.txt", 40, 12);
    let (_, row) = cell_of(&mut view, "beta", 0);
    let empty = (7, row + 1);
    assert_eq!(text(LINES, &mut view, empty, empty), "\n");
    assert_eq!(text(LINES, &mut view, (3, row), empty), "ta\n\n");
}

#[test]
fn a_row_below_the_last_line_is_the_end_of_the_last_line() {
    let (mut view, _tmp) = viewer(LINES, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "delta", 2);
    for to in [(1, 9), (40, 11), (1, 11)] {
        assert_eq!(text(LINES, &mut view, from, to), "lta", "{to:?}");
        assert_eq!(text(LINES, &mut view, to, to), "a", "{to:?}");
    }
}

#[test]
fn a_cell_outside_the_document_area_is_the_nearest_cell_in_it() {
    let (mut view, _tmp) = viewer(LINES, "doc.txt", 80, 8);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    let doc = (1..=80)
        .find(|&col| matches!(hit(view.view_mut(), col, 3), Hit::Document(_)))
        .unwrap();
    let from = (doc + 2, 3);
    let same = |view: &mut EventLoop, outside: (u16, u16), inside: (u16, u16)| {
        let wanted = range(view, from, inside);
        assert!(wanted.is_some(), "{inside:?}");
        assert_eq!(range(view, from, outside), wanted, "{outside:?}");
    };
    // The breadcrumbs and above, the status row and below.
    same(&mut view, (doc + 1, 1), (doc + 1, 2));
    same(&mut view, (doc + 1, 0), (doc + 1, 2));
    same(&mut view, (doc + 1, 8), (doc + 1, 7));
    same(&mut view, (doc + 1, 9), (doc + 1, 7));
    same(&mut view, (doc + 1, u16::MAX), (doc + 1, 7));
    // The pane and left of the screen, right of the screen.
    same(&mut view, (doc - 1, 5), (doc, 5));
    same(&mut view, (1, 5), (doc, 5));
    same(&mut view, (0, 5), (doc, 5));
    same(&mut view, (81, 5), (80, 5));
    same(&mut view, (u16::MAX, 5), (80, 5));
    same(&mut view, (0, 0), (doc, 2));
    same(&mut view, (u16::MAX, u16::MAX), (80, 7));
    // The first column of the document area is not the pane's last.
    assert_ne!(
        range(&mut view, from, (doc, 2)),
        range(&mut view, from, (doc + 3, 2))
    );
}

#[test]
fn the_rows_are_those_the_view_shows_once_it_is_scrolled() {
    let text: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    let (mut view, _tmp) = viewer(&text, "doc.txt", 40, 8);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 12}),
    );
    let shown = screen(&mut view)[1].trim().to_owned();
    assert_ne!(shown, "line 1", "the fixture is scrolled");
    let first = format!("{shown}\n");
    let wanted = text.find(&first).unwrap();
    assert_eq!(range(&mut view, (1, 2), (1, 2)), Some((wanted, wanted + 1)));
    // Above the first row is the first row, not a line scrolled away.
    assert_eq!(range(&mut view, (1, 2), (1, 1)), Some((wanted, wanted + 1)));
}

#[test]
fn there_is_no_range_in_the_record_view_or_in_an_empty_document() {
    let wide = "short words\n\n| name-aaaa | col-bbbbbbbbbb |\n|---|---|\n| row1-aaaa | b1-bbbbbbbbbbb |\n\ntail\n";
    let (mut view, _tmp) = viewer(wide, "wide.md", 40, 12);
    assert!(range(&mut view, (3, 3), (20, 5)).is_some());
    ok(&mut view, "view.cursor", json!({"line": 5}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    assert_eq!(range(&mut view, (3, 3), (20, 5)), None);

    let (mut view, _tmp) = viewer("", "empty.txt", 40, 12);
    assert_eq!(range(&mut view, (3, 3), (20, 5)), None);
}

const TABLE: &str = "| aa | bb |\n|---|---|\n| cc | dd |\n\nafter\n";

/// A viewer on [`TABLE`], and the cell of the first `a` of `aa`: the
/// row reads ` aa │ bb`, so the separator is three cells right of it,
/// with a blank cell on either side, and `bb` starts five cells right.
fn table() -> (EventLoop, (u16, u16), tempfile::TempDir) {
    let (mut view, tmp) = viewer(TABLE, "table.md", 40, 12);
    let (col, row) = cell_of(&mut view, "aa", 0);
    assert_eq!(cell_of(&mut view, "│", 0), (col + 3, row));
    assert_eq!(cell_of(&mut view, "bb", 0), (col + 5, row));
    for blank in [col + 2, col + 3, col + 4] {
        assert_eq!(source_offset(view.view_mut(), blank, row), None);
    }
    (view, (col, row), tmp)
}

#[test]
fn a_separator_at_the_end_the_drag_starts_from_is_the_character_right_of_it() {
    let (mut view, (col, row), _tmp) = table();
    for separator in [col + 2, col + 3, col + 4] {
        // To the second `b`, and the same drag the other way round.
        let (first, last) = ((separator, row), (col + 6, row));
        assert_eq!(text(TABLE, &mut view, first, last), "bb", "{separator}");
        assert_eq!(text(TABLE, &mut view, last, first), "bb", "{separator}");
    }
}

#[test]
fn a_separator_at_the_end_the_drag_stops_at_is_the_character_left_of_it() {
    let (mut view, (col, row), _tmp) = table();
    for separator in [col + 2, col + 3, col + 4] {
        let (first, last) = ((col, row), (separator, row));
        assert_eq!(text(TABLE, &mut view, first, last), "aa", "{separator}");
        assert_eq!(text(TABLE, &mut view, last, first), "aa", "{separator}");
    }
}

#[test]
fn a_separator_at_either_end_of_a_drag_over_several_rows_takes_no_character_beyond_the_pointer() {
    let (mut view, (col, row), _tmp) = table();
    let (_, below) = cell_of(&mut view, "cc", 0);
    let (bb, cc) = (TABLE.find("bb").unwrap(), TABLE.find("cc").unwrap());
    let first = (col + 3, row);
    let last = (col + 3, below);
    assert_eq!(range(&mut view, first, last), Some((bb, cc + 2)));
    assert_eq!(range(&mut view, last, first), Some((bb, cc + 2)));
}

#[test]
fn a_drag_between_two_cells_of_one_separator_has_no_range() {
    let (mut view, (col, row), _tmp) = table();
    assert_eq!(range(&mut view, (col + 2, row), (col + 4, row)), None);
    assert_eq!(range(&mut view, (col + 4, row), (col + 2, row)), None);
    assert_eq!(range(&mut view, (col + 2, row), (col + 3, row)), None);
}

#[test]
fn one_cell_of_a_separator_is_the_character_left_of_it() {
    let (mut view, (col, row), _tmp) = table();
    let at = (col + 3, row);
    let a = TABLE.find("aa").unwrap() + 1;
    assert_eq!(range(&mut view, at, at), Some((a, a + 1)));
}

// ----- rows that draw markup only: a code block's frame, a table's rule

const CODE_TEXT: &str = "fn main() {\n    let x = 1;\n}";

/// `DOC` at 40 by 24, and the cells of `fn main` and of the closing
/// brace. The row above the first is the top of the code block's frame,
/// the row below the second its bottom; neither shows any source.
fn framed() -> (EventLoop, (u16, u16), (u16, u16), tempfile::TempDir) {
    let (mut view, tmp) = viewer(DOC, "doc.md", 40, 24);
    let first = cell_of(&mut view, "fn main", 0);
    let last = cell_of(&mut view, "}", 0);
    let rows = screen(&mut view);
    assert!(rows[usize::from(first.1) - 2].starts_with('┌'), "{rows:?}");
    assert!(rows[usize::from(last.1)].starts_with('└'), "{rows:?}");
    for row in [first.1 - 1, last.1 + 1] {
        for col in 1..=40 {
            assert_eq!(source_offset(view.view_mut(), col, row), None);
        }
    }
    (view, first, last, tmp)
}

#[test]
fn the_bottom_of_a_code_frame_at_an_end_of_a_drag_is_the_end_of_the_code_and_no_fence() {
    let (mut view, first, last, _tmp) = framed();
    for col in [1, first.0, 20, 40] {
        let frame = (col, last.1 + 1);
        assert_eq!(text(DOC, &mut view, first, frame), CODE_TEXT, "{col}");
        assert_eq!(text(DOC, &mut view, frame, first), CODE_TEXT, "{col}");
    }
}

#[test]
fn the_top_of_a_code_frame_at_an_end_of_a_drag_is_the_start_of_the_code_and_no_fence() {
    let (mut view, first, last, _tmp) = framed();
    for col in [1, first.0, 20, 40] {
        let frame = (col, first.1 - 1);
        assert_eq!(text(DOC, &mut view, frame, last), CODE_TEXT, "{col}");
        assert_eq!(text(DOC, &mut view, last, frame), CODE_TEXT, "{col}");
    }
}

#[test]
fn a_drag_from_the_top_of_a_code_frame_to_its_bottom_is_the_code() {
    let (mut view, first, last, _tmp) = framed();
    let (top, bottom) = ((5, first.1 - 1), (30, last.1 + 1));
    assert_eq!(text(DOC, &mut view, top, bottom), CODE_TEXT);
    assert_eq!(text(DOC, &mut view, bottom, top), CODE_TEXT);
}

#[test]
fn a_drag_that_stays_on_one_row_of_a_code_frame_has_no_range() {
    let (mut view, first, last, _tmp) = framed();
    for row in [first.1 - 1, last.1 + 1] {
        assert_eq!(range(&mut view, (3, row), (3, row)), None, "{row}");
        assert_eq!(range(&mut view, (3, row), (30, row)), None, "{row}");
        assert_eq!(range(&mut view, (30, row), (3, row)), None, "{row}");
    }
}

#[test]
fn a_drag_from_outside_a_code_block_to_its_frame_takes_nothing_of_the_block() {
    let (mut view, first, last, _tmp) = framed();
    let title = cell_of(&mut view, "# Title", 2);
    let end = cell_of(&mut view, "end", 2);
    let top = (10, first.1 - 1);
    let bottom = (10, last.1 + 1);
    for (from, to) in [(title, top), (top, title)] {
        let got = text(DOC, &mut view, from, to);
        assert!(got.starts_with("Title"), "{got:?}");
        assert!(got.contains("| x |"), "{got:?}");
        assert!(!got.contains('`'), "{got:?}");
    }
    for (from, to) in [(bottom, end), (end, bottom)] {
        let got = text(DOC, &mut view, from, to);
        assert!(got.ends_with("end"), "{got:?}");
        assert!(!got.contains('`'), "{got:?}");
        assert!(!got.contains('}'), "{got:?}");
    }
}

#[test]
fn the_rule_of_a_table_at_an_end_of_a_drag_takes_nothing_of_the_rule() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", 40, 24);
    let a = cell_of(&mut view, "a      │", 0);
    // `日本語` is six cells wide, so `x` is not where its characters count to.
    let x = (11, a.1 + 2);
    assert_eq!(
        source_offset(view.view_mut(), x.0, x.1),
        Some(DOC.find("x |").unwrap())
    );
    let rule = (6, a.1 + 1);
    for col in 1..=40 {
        assert_eq!(source_offset(view.view_mut(), col, rule.1), None);
    }
    for (from, to) in [(a, rule), (rule, a)] {
        assert_eq!(text(DOC, &mut view, from, to), "a | b");
    }
    for (from, to) in [(rule, x), (x, rule)] {
        let got = text(DOC, &mut view, from, to);
        assert!(got.starts_with("日本語"), "{got:?}");
        assert!(got.ends_with('x'), "{got:?}");
        assert!(!got.contains('-'), "{got:?}");
    }
    assert_eq!(range(&mut view, rule, (20, rule.1)), None);
}
