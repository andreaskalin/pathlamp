//! A click in the directory pane, what holds today and stays: with the pane
//! focused no row moves; a pane that lists another directory than the
//! current one is only focused; the document does not move; the focus taken
//! without a click goes to the document's place in the listing; and what
//! follows a click acts on the entry clicked.

mod mouse_common;
mod pane_click_listing_common;

use pane_click_listing_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

#[test]
fn a_click_on_any_row_of_the_focused_pane_scrolls_nothing() {
    let dir = listed();
    for margin in [0, 2, 5] {
        let mut view = on_directory(&dir, margin);
        ok(&mut view, "pane.toggle", json!({"name": "dir"}));
        for row in 0..ROWS {
            // The cursor in the middle, the listing some way down.
            place(&mut view, 10, 14);
            let before = listing(&mut view);
            assert_eq!(before, listing_from(top(&mut view)));
            let index = top(&mut view) + u64::from(row);

            click(&mut view, COL, FIRST + row);

            let what = format!("margin {margin}, row {row}");
            assert_eq!(listing(&mut view), before, "{what}");
            assert_eq!(cursor(&mut view), index + 1, "{what}");
        }
    }
}

#[test]
fn a_click_on_a_pane_of_another_directory_than_the_documents_only_focuses_it() {
    let (first, second) = (listed(), listed());
    std::fs::write(second.path().join("e00"), "x\n").unwrap();
    let mut view = on_directory(&first, 2);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.close", json!({"name": "dir"}));
    let path = json!({"path": second.path().to_str().unwrap()});
    ok(&mut view, "dir.open", path);
    ok(
        &mut view,
        "pane.open",
        json!({"name": "dir", "focus": false}),
    );
    assert_eq!(listing(&mut view), listing_from(0));
    place(&mut view, 0, 1);
    let line = cursor(&mut view);

    click(&mut view, COL, FIRST + 5);

    assert_eq!(focus(&mut view), "dir");
    assert_eq!(listing(&mut view)[0], "e00", "the current directory");
    assert_eq!(cursor(&mut view), line, "the row clicked is not moved to");
}

#[test]
fn a_click_in_the_pane_does_not_move_the_document() {
    let dir = listed();
    let path = dir.path().join("zz.txt");
    let text: String = (0..60).map(|i| format!("line {i}\n")).collect();
    std::fs::write(&path, text).unwrap();
    let size = Size {
        width: 60,
        height: 12,
    };
    let mut view = viewing_path(&path, size, true);
    place(&mut view, 20, 24);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    let shown = document(&mut view);
    let at = (top(&mut view), cursor(&mut view));

    // The click that focuses the pane, and one in the focused pane.
    for row in [1, 7] {
        click(&mut view, COL, FIRST + row);
        assert_eq!(focus(&mut view), "dir");
        assert_eq!(document(&mut view), shown, "row {row}");
    }

    ok(&mut view, "pane.focus", json!({"name": "document"}));
    assert_eq!((top(&mut view), cursor(&mut view)), at);
}

#[test]
fn the_focus_taken_without_a_click_goes_to_the_files_entry() {
    let dir = listed();
    for margin in [0, 2] {
        for pane in [0, 10, 20] {
            let mut view = beside_file(&dir, margin, pane, pane + 4);

            ok(&mut view, "pane.focus", json!({"name": "dir"}));

            let what = format!("margin {margin}, the pane was {pane} down");
            assert_eq!(cursor(&mut view), FILE + 1, "{what}");
            // The file's entry is the first row.
            assert_eq!(listing(&mut view), listing_from(FILE), "{what}");
        }
    }
}

#[test]
fn the_focus_taken_without_a_click_goes_to_the_documents_place_in_its_listing() {
    let dir = listed();
    for left in [Left::Closed, Left::Contents] {
        for margin in [0, 2] {
            for (down, on) in [(0, 0), (8, 14), (12, 18), (20, 26)] {
                let mut view = both(&dir, margin, left, 10, 14);
                place(&mut view, down, on);

                ok(&mut view, "pane.focus", json!({"name": "dir"}));

                let what = format!("{left:?}, margin {margin}, document {down} down");
                assert_eq!(cursor(&mut view), on + 1, "{what}");
                assert_eq!(listing(&mut view), listing_from(down), "{what}");
            }
        }
    }
}

/// Clicks the pane's `row`th row, then moves down and up again and opens with
/// `enter`: each acts on the entry clicked.
fn used(view: &mut EventLoop, row: u16) {
    let entry = listing(view)[usize::from(row)].clone();

    click(view, COL, FIRST + row);

    assert_eq!(name(cursor(view) - 1), entry, "row {row}");
    let line = cursor(view);
    key(view, "j");
    assert_eq!(cursor(view), line + 1, "row {row}, j");
    key(view, "k");
    assert_eq!(cursor(view), line, "row {row}, k");
    key(view, "enter");
    assert_eq!(current(view), entry, "row {row}, enter");
}

#[test]
fn a_motion_and_enter_after_a_click_act_on_the_entry_clicked() {
    let dir = listed();
    for margin in [0, 2] {
        for row in 0..ROWS {
            let mut view = beside_file(&dir, margin, 0, 4);
            used(&mut view, row);

            let mut view = both(&dir, margin, Left::Closed, 10, 14);
            place(&mut view, 20, 26);
            used(&mut view, row);
        }
    }
}
