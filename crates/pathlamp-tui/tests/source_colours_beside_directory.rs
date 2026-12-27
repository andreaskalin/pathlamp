//! Markdown shown as it is written keeps its colours while the directory
//! pane is the one that is used, beside it (markdown 6,
//! markdown-source-colours): the session's document is the directory then,
//! and the area goes on showing the file.

mod source_colours_common;

use serde_json::json;
use source_colours_common::*;

#[test]
fn the_colours_stay_while_the_directory_pane_has_the_focus() {
    let text = "# Head\n\nsome *em*\n\n```rust\nfn main() {}\n```\n\nend\n";
    let mut v = written(text, TALL);
    v.settle();
    v.ok("view.goto", json!({"target": "bottom"}));
    v.ok("pane.toggle", json!({"name": "dir"}));
    v.settle();
    let rows = v.screen();
    let row = |needle: &str| {
        let y = rows.iter().position(|row| row.contains(needle));
        y.unwrap_or_else(|| panic!("no {needle:?}: {rows:#?}"))
    };
    for (needle, class) in [
        ("# Head", "heading.1"),
        ("*em*", "emphasis"),
        ("fn main", "token.keyword"),
    ] {
        let y = row(needle);
        let before = rows[y].split(needle).next().unwrap().chars().count();
        assert!(before > 10, "the pane is beside it: {rows:#?}");
        let cell = (before as u16, y as u16);
        assert_eq!(v.style(cell), look("dark", class), "{needle}");
    }
}
