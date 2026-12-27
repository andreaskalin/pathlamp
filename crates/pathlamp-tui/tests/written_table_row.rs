//! `view.format` on a wrapped table row keeps the place on the screen, as in a
//! paragraph.

mod written_common;

use pathlamp_tui::Size;
use serde_json::json;
use written_common::*;

/// The cursor's row on the screen before the switch and after it, from a row
/// some rows below the top, which is in the long text of `text`.
fn rows(text: &str) -> (u64, u64) {
    let size = Size {
        width: 30,
        height: 14,
    };
    let mut v = viewer_with(&[("doc.md", text)], size, &[]);
    v.ok("view.wrap", json!({"enabled": true}));
    v.ok("view.scroll", json!({"unit": "line", "count": 14}));
    v.ok("view.column", json!({"enabled": true}));
    let step = json!({"target": "row", "direction": "next", "count": 7});
    v.ok("view.goto", step);
    v.settle();
    let before = v.place().row;
    v.write_out();
    v.settle();
    (before, v.place().row)
}

/// The rows of the cell and of the line it is written on are of other widths, so
/// the cursor is a few rows off, but not at the top.
#[test]
fn the_text_at_the_top_stays_there() {
    let long: String = (0..120).map(|i| format!("word{i:03} ")).collect();
    let after = "a paragraph\n\n".repeat(30);
    let table = format!("| k | wide |\n|--|--|\n| b | {long} |\n\n{after}");
    let (before, now) = rows(&table);
    assert!(before > 5, "the premise: row {before}");
    assert!(before.abs_diff(now) <= 3, "from row {before} to {now}");
}
