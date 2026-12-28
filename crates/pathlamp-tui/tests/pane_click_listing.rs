//! A click in the directory pane does not scroll it when its listing is the
//! document too: the pane has not the focus, the two are scrolled to
//! different places, and the rows of the pane stay under the pointer.

mod mouse_common;
mod pane_click_listing_common;

use pane_click_listing_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// How the focus leaves the pane so that the document shows its listing.
#[derive(Debug, Clone, Copy)]
enum Left {
    /// The pane is closed, and opened again without the focus.
    Closed,
    /// The focus moves to the table of contents.
    Contents,
}

/// A viewer with the listing in the pane `pane` lines down, its cursor on
/// entry `on`, and the same listing as the document, not yet moved.
fn both(dir: &tempfile::TempDir, margin: usize, left: Left, pane: u64, on: u64) -> EventLoop {
    let mut view = on_directory(dir, margin);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    place(&mut view, pane, on);
    match left {
        Left::Closed => {
            ok(&mut view, "pane.close", json!({"name": "dir"}));
            ok(
                &mut view,
                "pane.open",
                json!({"name": "dir", "focus": false}),
            );
        }
        Left::Contents => {
            ok(&mut view, "pane.open", json!({"name": "toc"}));
        }
    }
    view
}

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
