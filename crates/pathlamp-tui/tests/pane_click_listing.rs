//! A click in the directory pane never scrolls it, whatever the document is:
//! the pane has not the focus and is scrolled elsewhere than the document's
//! place in the listing, and its rows stay under the pointer.

mod mouse_common;
mod pane_click_listing_common;

use pane_click_listing_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Clicks the pane's `row`th row and says what went wrong: the pane's rows
/// must stay, and the cursor be on the entry clicked.
fn clicked(view: &mut EventLoop, row: u16) -> Result<(), String> {
    let before = listing(view);
    let entry = before[usize::from(row)].clone();

    click(view, COL, FIRST + row);

    assert_eq!(focus(view), "dir");
    let on = name(cursor(view) - 1);
    let after = listing(view);
    if after != before {
        return Err(format!(
            "row {row}: the pane went from {} to {}",
            before[0], after[0]
        ));
    }
    if on != entry {
        return Err(format!("row {row}: the cursor is on {on}, not {entry}"));
    }
    Ok(())
}

#[test]
fn a_click_leaves_the_pane_when_the_document_is_two_rows_up() {
    let dir = listed();
    let mut view = on_directory(&dir, 2);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    place(&mut view, 14, 18);
    ok(&mut view, "pane.close", json!({"name": "dir"}));
    ok(
        &mut view,
        "pane.open",
        json!({"name": "dir", "focus": false}),
    );
    place(&mut view, 12, 16);
    assert_eq!(listing(&mut view), listing_from(14));

    clicked(&mut view, 3).unwrap();
}

#[test]
fn a_click_on_any_row_leaves_the_pane_wherever_the_document_is() {
    let dir = listed();
    let mut failures = Vec::new();
    for left in [Left::Closed, Left::Contents] {
        for margin in [0, 2] {
            // The document above the pane's place, below it, and far off
            // on both sides; its cursor in different rows.
            for (down, on) in [(0, 0), (8, 14), (12, 18), (20, 26)] {
                // Every row, the one of the pane's cursor (4) among them.
                for row in 0..ROWS {
                    let mut view = both(&dir, margin, left, 10, 14);
                    assert_eq!(listing(&mut view), listing_from(10));
                    place(&mut view, down, on);
                    if let Err(why) = clicked(&mut view, row) {
                        failures.push(format!(
                            "{left:?}, margin {margin}, document {down} down on {on}, {why}"
                        ));
                        // One row of a place says enough.
                        break;
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_click_on_any_row_leaves_the_pane_and_the_file_that_is_the_document() {
    let dir = listed();
    let mut failures = Vec::new();
    for margin in [0, 2] {
        // The file's entry below the pane's rows, among them and above them.
        for pane in [0, 10, 20] {
            for row in 0..ROWS {
                let mut view = beside_file(&dir, margin, pane, pane + 4);
                assert_eq!(listing(&mut view), listing_from(pane));
                let shown = document(&mut view);

                let done = clicked(&mut view, row).and_then(|()| {
                    let now = (top(&mut view), document(&mut view));
                    if now.0 != pane {
                        return Err(format!("row {row}: the pane's top is {}", now.0));
                    }
                    if now.1 != shown {
                        return Err(format!("row {row}: the document shows {:?}", now.1[0]));
                    }
                    ok(&mut view, "pane.focus", json!({"name": "document"}));
                    let at = (top(&mut view), cursor(&mut view));
                    if at != (20, 25) {
                        return Err(format!("row {row}: the document is at {at:?}"));
                    }
                    Ok(())
                });
                if let Err(why) = done {
                    failures.push(format!("margin {margin}, pane {pane} down, {why}"));
                    break;
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_second_click_on_the_same_row_is_on_the_same_entry() {
    let dir = listed();
    let beside = beside_file(&dir, 2, 10, 14);
    let mut same = both(&dir, 2, Left::Closed, 10, 14);
    place(&mut same, 20, 26);
    let mut failures = Vec::new();
    for (what, mut view) in [("a file", beside), ("the listing", same)] {
        let entry = listing(&mut view)[0].clone();
        for nth in ["first", "second"] {
            click(&mut view, COL, FIRST);
            let on = name(cursor(&mut view) - 1);
            if on != entry {
                failures.push(format!("{what}, {nth} click: on {on}, not {entry}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Entries wider than the pane, listed before the files.
fn wide() -> tempfile::TempDir {
    let dir = listed();
    for index in 0..3 {
        let long = format!("e{index}{}", "a".repeat(80));
        std::fs::write(dir.path().join(long), "x\n").unwrap();
    }
    dir
}

/// The pane's sideways scroll, which it keeps to itself: its rows do not show
/// it, so it is asked for once the click has focused the pane.
fn kept_sideways(view: &mut EventLoop, what: &str) -> Result<(), String> {
    let rows = listing(view);
    click(view, COL, FIRST + 4);
    let offset = info(view)["hscroll"].clone();
    if offset != 12 || listing(view) != rows {
        return Err(format!(
            "{what}: sideways {offset}, first row {}",
            listing(view)[0]
        ));
    }
    Ok(())
}

#[test]
fn a_click_keeps_the_sideways_scroll_of_the_pane() {
    let dir = wide();
    let sideways = json!({"offset": 12});
    let mut failures = Vec::new();

    let mut view = beside_file(&dir, 2, 0, 4);
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    place(&mut view, 0, 4);
    assert_eq!(
        ok(&mut view, "view.hscroll", sideways.clone())["offset"],
        12
    );
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    failures.extend(kept_sideways(&mut view, "a file").err());

    let mut view = on_directory(&dir, 2);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(ok(&mut view, "view.hscroll", sideways)["offset"], 12);
    ok(&mut view, "pane.close", json!({"name": "dir"}));
    ok(
        &mut view,
        "pane.open",
        json!({"name": "dir", "focus": false}),
    );
    ok(&mut view, "view.hscroll", json!({"offset": 0}));
    failures.extend(kept_sideways(&mut view, "the listing").err());

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
