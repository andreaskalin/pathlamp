//! A click in the directory pane, what holds today and stays: with the pane
//! focused no row moves; a pane that lists another directory than the
//! current one is only focused; the document does not move.

mod mouse_common;
mod pane_click_listing_common;

use pane_click_listing_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

/// The rows of the document area, right of the open pane.
fn document(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1]
        .iter()
        .map(|row| row.split_once('│').unwrap().1.to_owned())
        .collect()
}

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
