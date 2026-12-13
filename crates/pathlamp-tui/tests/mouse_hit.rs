//! `pathlamp_tui::mouse::hit`: what is at a cell of the screen, as a
//! pure function of the view. A cell is 1-based, as the terminal counts.
//!
//! The click and the wheel are thin layers on this answer
//! (`mouse_nav.rs`); selecting with the mouse reads the source offset
//! from it (`source_offset`).

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::mouse::{DocCell, Hit, PaneEntry, hit, source_offset};
use pathlamp_tui::{EventLoop, Size, ViewState, Viewing};
use proptest::prelude::*;
use serde_json::json;

const DOC: &str = "\
# Title

Some words before the [link text that wraps across rows](other.md) and then more.

| a | b |
|---|---|
| [cell](other.md) | x |

See [web](https://example.com/x) and [gone](missing.md).

a plain paragraph here

short

end
";

fn size() -> Size {
    Size {
        width: 40,
        height: 20,
    }
}

fn viewer() -> (EventLoop, tempfile::TempDir) {
    viewing_file("doc.md", DOC, size(), true)
}

fn at(view: &mut EventLoop, col: u16, row: u16) -> Hit {
    hit(view.view_mut(), col, row)
}

/// The document cell at the screen cell, which must be one.
fn doc_cell(view: &mut EventLoop, col: u16, row: u16) -> DocCell {
    match at(view, col, row) {
        Hit::Document(Some(cell)) => cell,
        other => panic!("({col}, {row}) is {other:?}"),
    }
}

fn offset_of(text: &str, needle: &str, skip: usize) -> usize {
    text.find(needle).unwrap() + skip
}

// ----- the screen and its chrome

#[test]
fn a_cell_that_is_not_on_the_screen_is_outside() {
    let (mut view, _tmp) = viewer();
    for (col, row) in [
        (0, 0),
        (0, 5),
        (5, 0),
        (41, 5),
        (5, 21),
        (u16::MAX, 5),
        (5, u16::MAX),
        (u16::MAX, u16::MAX),
    ] {
        assert_eq!(at(&mut view, col, row), Hit::Outside, "({col}, {row})");
    }
    assert_ne!(at(&mut view, 40, 20), Hit::Outside, "the last cell");
    assert_ne!(at(&mut view, 1, 1), Hit::Outside, "the first cell");
}

#[test]
fn a_view_without_a_client_has_no_cells() {
    assert_eq!(hit(&ViewState::default(), 1, 1), Hit::Outside);
    assert_eq!(source_offset(&ViewState::default(), 1, 1), None);
}

#[test]
fn the_breadcrumbs_and_the_status_rows_are_chrome() {
    let (mut view, _tmp) = viewer();
    for col in [1, 7, 40] {
        assert_eq!(at(&mut view, col, 1), Hit::Chrome, "breadcrumbs, {col}");
        assert_eq!(at(&mut view, col, 20), Hit::Chrome, "status, {col}");
    }
}

// ----- the document area

#[test]
fn a_cell_of_text_has_its_row_s_source_line_and_its_own_source_offset() {
    let (mut view, _tmp) = viewer();
    let (col, row) = cell_of(&mut view, "plain", 3);
    let cell = doc_cell(&mut view, col, row);
    assert_eq!(cell.source_line, 11);
    assert_eq!(cell.offset, Some(offset_of(DOC, "plain paragraph", 3)));
    assert_eq!(cell.link, None);
    assert_eq!(
        source_offset(view.view_mut(), col, row),
        cell.offset,
        "`source_offset` is the cell's offset"
    );
}

#[test]
fn the_layout_line_is_the_row_s_counted_from_the_top_line() {
    let (mut view, _tmp) = viewer();
    let (_, row) = cell_of(&mut view, "# Title", 0);
    assert_eq!(doc_cell(&mut view, 3, row).line, 0);
    let (col, second) = cell_of(&mut view, "then more", 0);
    let first = cell_of(&mut view, "Some words", 0).1;
    let cell = doc_cell(&mut view, col, second);
    assert_eq!(cell.line, usize::from(second - 2), "one row, one line");
    assert!(second > first, "wrapped");
    assert_eq!(cell.source_line, 3, "the one source line of the paragraph");
}

#[test]
fn a_cell_of_a_link_has_the_link_s_id_on_every_row_of_it_and_no_cell_beside_it_has() {
    let (mut view, _tmp) = viewer();
    let (col, row) = cell_of(&mut view, "link text", 0);
    let first = doc_cell(&mut view, col, row);
    assert_eq!(first.link.as_deref(), Some("l1"));
    assert_eq!(first.offset, Some(offset_of(DOC, "link text", 0)));
    assert_eq!(doc_cell(&mut view, col - 1, row).link, None, "before");

    let (col, row) = cell_of(&mut view, "rows", 3);
    assert_eq!(
        doc_cell(&mut view, col, row).link.as_deref(),
        Some("l1"),
        "the last cell, on the link's second row"
    );
    assert_eq!(doc_cell(&mut view, col + 1, row).link, None, "after");

    let (col, row) = cell_of(&mut view, "gone", 1);
    assert_eq!(doc_cell(&mut view, col, row).link.as_deref(), Some("l4"));
}

#[test]
fn blank_space_right_of_a_line_has_the_row_s_line_and_no_offset() {
    let (mut view, _tmp) = viewer();
    let (_, row) = cell_of(&mut view, "short", 0);
    let cell = doc_cell(&mut view, 39, row);
    assert_eq!((cell.source_line, cell.offset, cell.link), (13, None, None));
    assert_eq!(source_offset(view.view_mut(), 39, row), None);
}

#[test]
fn a_row_below_the_last_line_shows_no_line() {
    let (mut view, _tmp) = viewer();
    let (_, end) = cell_of(&mut view, "end", 0);
    assert_eq!(at(&mut view, 3, end + 1), Hit::Document(None));
    assert_eq!(at(&mut view, 3, 19), Hit::Document(None));
    assert_eq!(source_offset(view.view_mut(), 3, 19), None);
}

#[test]
fn a_cell_of_the_line_number_gutter_has_the_row_s_line_and_no_offset() {
    let text = "# Code\n\n```\nalpha\nbeta\ngamma\n```\n";
    let (mut view, _tmp) = viewing_file("code.md", text, size(), true);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.code_line_numbers"}),
    );
    let (col, row) = cell_of(&mut view, "beta", 0);
    let gutter = doc_cell(&mut view, 1, row);
    assert_eq!((gutter.source_line, gutter.offset), (5, None));
    let code = doc_cell(&mut view, col + 1, row);
    assert_eq!(code.offset, Some(offset_of(text, "beta", 1)));
}

#[test]
fn a_cell_of_a_source_file_s_line_numbers_has_the_row_s_line_and_no_offset() {
    let text: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    let (mut view, _tmp) = viewing_file("long.txt", &text, size(), true);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.line_numbers"}),
    );
    let (col, row) = cell_of(&mut view, "line 7", 0);
    assert!(col > 1, "there is a gutter");
    let gutter = doc_cell(&mut view, 1, row);
    assert_eq!((gutter.source_line, gutter.offset), (7, None));
    let text_cell = doc_cell(&mut view, col + 5, row);
    assert_eq!(text_cell.offset, Some(offset_of(&text, "line 7", 5)));
}

const TABLE: &str = "\
| [name-aaaa](other.md) | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| [row1-aaaa](other.md) | b1-bbbbbbbbbbb | [c1-link](third.md) | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |
";

#[test]
fn scrolled_sideways_a_cell_maps_to_what_it_shows_and_the_frozen_column_to_its_own_text() {
    let (mut view, _tmp) = viewing_file(
        "wide.md",
        TABLE,
        Size {
            width: 40,
            height: 12,
        },
        true,
    );
    ok(&mut view, "view.hscroll", json!({"count": 20}));

    let (col, row) = cell_of(&mut view, "-link", 2);
    let scrolled = doc_cell(&mut view, col, row);
    assert_eq!(scrolled.offset, Some(offset_of(TABLE, "c1-link", 4)));
    assert_eq!(scrolled.source_line, 3);
    assert!(scrolled.link.is_some());

    let (col, row) = cell_of(&mut view, "row1-aaaa", 2);
    let frozen = doc_cell(&mut view, col, row);
    assert_eq!(frozen.offset, Some(offset_of(TABLE, "row1-aaaa", 2)));
    assert!(frozen.link.is_some());
    assert_ne!(frozen.link, scrolled.link);

    let (col, row) = cell_of(&mut view, "row2-aaaa", 2);
    let plain = doc_cell(&mut view, col, row);
    assert_eq!(plain.offset, Some(offset_of(TABLE, "row2-aaaa", 2)));
    assert_eq!((plain.source_line, plain.link), (4, None));
}

// ----- panes

fn panes_size() -> Size {
    Size {
        width: 80,
        height: 15,
    }
}

fn pane(view: &mut EventLoop, col: u16, row: u16) -> (String, bool, Option<PaneEntry>) {
    match at(view, col, row) {
        Hit::Pane {
            name,
            focused,
            entry,
        } => (name, focused, entry),
        other => panic!("({col}, {row}) is {other:?}"),
    }
}

const TOC_DOC: &str = "\
# One

intro

## Two

two text

### Three

three text

# Five

five text
";

#[test]
fn a_pane_s_title_row_divider_and_empty_rows_are_the_pane_with_no_entry() {
    let (mut view, _tmp) = viewing_file("toc.md", TOC_DOC, panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    assert_eq!(pane(&mut view, 5, 2), ("toc".into(), true, None), "title");
    for row in [2, 3, 8, 14] {
        assert_eq!(
            pane(&mut view, 32, row),
            ("toc".into(), true, None),
            "the divider at row {row}"
        );
    }
    assert_eq!(
        pane(&mut view, 5, 10),
        ("toc".into(), true, None),
        "below the last heading"
    );
    assert!(
        matches!(at(&mut view, 33, 3), Hit::Document(Some(_))),
        "the first column of the document"
    );
    assert_eq!(at(&mut view, 5, 1), Hit::Chrome);
    assert_eq!(at(&mut view, 5, 15), Hit::Chrome);
}

#[test]
fn a_row_of_the_toc_pane_is_the_heading_it_lists() {
    let (mut view, _tmp) = viewing_file("toc.md", TOC_DOC, panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    assert_eq!(
        pane(&mut view, 4, 3),
        ("toc".into(), false, Some(PaneEntry::Toc { line: 1 })),
        "the first heading, on the row below the title"
    );
    for (heading, line) in [("Two", 5), ("Three", 9), ("Five", 13)] {
        let (col, row) = cell_of(&mut view, heading, 1);
        assert!(col < 32 && row > 3);
        assert_eq!(
            pane(&mut view, col, row),
            ("toc".into(), false, Some(PaneEntry::Toc { line })),
            "{heading}"
        );
        assert_eq!(pane(&mut view, 1, row).2, Some(PaneEntry::Toc { line }));
    }
}

#[test]
fn a_row_of_the_toc_pane_is_the_heading_it_lists_when_the_list_is_scrolled() {
    let text: String = (1..=40).map(|n| format!("# H{n}\n\ntext\n\n")).collect();
    let (mut view, _tmp) = viewing_file("many.md", &text, panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "view.cursor", json!({"line": 4 * 29 + 1}));
    let (col, row) = cell_of(&mut view, "H27", 0);
    assert!(col < 32 && row > 2, "the list is scrolled: ({col}, {row})");
    assert_eq!(
        pane(&mut view, col, row).2,
        Some(PaneEntry::Toc { line: 4 * 26 + 1 })
    );
}

#[test]
fn a_row_of_the_directory_pane_is_the_line_of_the_listing_it_shows() {
    let tmp = workdir();
    for name in ["a.md", "b.md", "c.md"] {
        std::fs::write(tmp.path().join(name), "# x\n").unwrap();
    }
    let mut view = viewing_path(&tmp.path().join("a.md"), panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    let on_a = cursor(&mut view);
    let (col, row) = cell_of(&mut view, "a.md", 1);
    assert!(col < 32);
    assert_eq!(
        pane(&mut view, col, row),
        (
            "dir".into(),
            true,
            Some(PaneEntry::Dir {
                line: usize::try_from(on_a).unwrap()
            })
        )
    );
    let (_, below) = cell_of(&mut view, "b.md", 1);
    assert_eq!(
        pane(&mut view, 20, below).2,
        Some(PaneEntry::Dir {
            line: usize::try_from(on_a).unwrap() + 1
        }),
        "blank space right of the name is the entry's row"
    );
    assert_eq!(pane(&mut view, 3, 14).2, None, "below the listing");
}

#[test]
fn a_row_of_the_history_pane_is_the_place_of_its_entry_in_the_list() {
    let tmp = workdir();
    let mut view = viewing_path(&tmp.path().join("other.md"), panes_size(), true);
    ok(
        &mut view,
        "nav.goto",
        json!({"path": tmp.path().join("third.md")}),
    );
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    let (col, row) = cell_of(&mut view, "other.md:", 0);
    assert!(col < 32);
    assert_eq!(
        pane(&mut view, col, row),
        (
            "history".into(),
            true,
            Some(PaneEntry::History { index: 0 })
        )
    );
    assert_eq!(
        pane(&mut view, col, row + 1).2,
        Some(PaneEntry::History { index: 1 })
    );
    assert_eq!(pane(&mut view, col, row + 2).2, None, "below the list");
}

#[test]
fn the_second_of_two_panes_starts_where_the_first_ends() {
    let (mut view, _tmp) = viewing_file(
        "toc.md",
        TOC_DOC,
        Size {
            width: 120,
            height: 15,
        },
        true,
    );
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    assert_eq!(pane(&mut view, 31, 3).0, "toc");
    assert_eq!(pane(&mut view, 32, 3), ("toc".into(), false, None));
    assert_eq!(pane(&mut view, 33, 2), ("history".into(), true, None));
    assert_eq!(
        pane(&mut view, 33, 3),
        (
            "history".into(),
            true,
            Some(PaneEntry::History { index: 0 })
        )
    );
    assert_eq!(pane(&mut view, 64, 3).2, None, "the second divider");
    assert!(matches!(at(&mut view, 65, 3), Hit::Document(Some(_))));
}

// ----- every cell, at every size

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// No cell and no size makes `hit` panic; a cell on the screen is
    /// never outside and a cell off it always is; an offset is one of
    /// the text, on the source line the row starts on or after it.
    #[test]
    fn every_cell_of_every_size_is_something_and_an_offset_is_in_the_text(
        width in 1u16..=90,
        height in 1u16..=30,
        pane in prop::sample::select(vec!["", "toc", "dir", "history"]),
        hscroll in 0i64..30,
        cells in prop::collection::vec((0u16..=100, 0u16..=40), 1..40),
        far in prop::collection::vec((any::<u16>(), any::<u16>()), 0..8),
    ) {
        let (mut view, _tmp) = viewing_file("doc.md", DOC, Size { width, height }, true);
        if !pane.is_empty() {
            ok(&mut view, "pane.toggle", json!({"name": pane}));
        }
        ok(&mut view, "view.hscroll", json!({"count": hscroll}));
        for (col, row) in cells.into_iter().chain(far) {
            let found = at(&mut view, col, row);
            let on_screen = (1..=width).contains(&col) && (1..=height).contains(&row);
            prop_assert_eq!(found == Hit::Outside, !on_screen, "({}, {})", col, row);
            let offset = source_offset(view.view_mut(), col, row);
            match found {
                Hit::Document(Some(cell)) => {
                    prop_assert_eq!(offset, cell.offset);
                    if let Some(offset) = cell.offset {
                        prop_assert!(offset < DOC.len());
                        let line = 1 + DOC[..offset].matches('\n').count();
                        prop_assert!(line >= cell.source_line, "{} on {:?}", line, cell);
                    }
                }
                _ => prop_assert_eq!(offset, None),
            }
        }
    }
}
