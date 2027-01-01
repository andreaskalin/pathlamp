//! Guard (release 5, rows-share-their-prefixes): in rows deep within quotes and
//! items the viewer shows, marks, selects and copies what it did, also where
//! the cell pointed at is one that the blocks around the text drew.

// Both helpers have the one that keeps files unwatched.
#![allow(clippy::duplicate_mod)]

mod mouse_common;
mod mouse_select_common;

use std::time::Duration;

use mouse_select_common::{click, copied, motion, release, selected, selecting};
use pathlamp_tui::EventLoop;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 20;

/// Two blocks of six levels, and rows of each written without any mark.
const DOCUMENT: &str = "\
top

> - > - - - w0 alpha\\
w1 beta\\
w2 gamma\\
w3 delta [iota](other.md) kappa lambda mu

between

> - > - - - x0\\
x1
>   >
>   >       ```
>   >       let first = \"a line of code that is wider than the window\";
>   >
>   >       ```

last
";

fn viewer() -> (EventLoop, tempfile::TempDir) {
    selecting(DOCUMENT, "doc.md", WIDTH, HEIGHT)
}

fn ok(view: &mut EventLoop, method: &str, params: serde_json::Value) -> serde_json::Value {
    mouse_common::ok(view, method, params)
}

/// The rows of the document on the screen.
fn body(view: &mut EventLoop) -> Vec<String> {
    let rows = mouse_common::screen(view);
    rows[1..rows.len() - 1]
        .iter()
        .map(|row| row.trim_end().to_owned())
        .filter(|row| !row.is_empty())
        .collect()
}

/// Under each row of the screen that has any, a `^` for every cell that is
/// drawn reversed.
fn reversed(view: &mut EventLoop) -> Vec<String> {
    view.draw().unwrap();
    let rows = mouse_common::screen(view);
    let mut out = Vec::new();
    for (y, row) in rows.iter().enumerate().take(rows.len() - 1).skip(1) {
        let y = u16::try_from(y).unwrap();
        let marks: String = (0..WIDTH)
            .map(|x| {
                let style = view.front_end().style_at(x, y);
                let is = style.is_some_and(|style| style.reverse);
                if is { '^' } else { ' ' }
            })
            .collect();
        if marks.contains('^') {
            out.push(row.trim_end().to_owned());
            out.push(marks.trim_end().to_owned());
        }
    }
    out
}

/// The 1-based cell of the first cell of `needle`.
fn cell(view: &mut EventLoop, needle: &str) -> (u16, u16) {
    let rows = mouse_common::screen(view);
    for (y, row) in rows.iter().enumerate() {
        if let Some(at) = row.find(needle) {
            let x = row[..at].chars().count() + 1;
            return (u16::try_from(x).unwrap(), u16::try_from(y + 1).unwrap());
        }
    }
    panic!("{needle:?} is not shown: {rows:#?}");
}

#[track_caller]
fn assert_rows(found: &[String], pinned: &str) {
    let found = found.join("\n");
    println!("{found}");
    assert_eq!(found, pinned.trim_end());
}

#[test]
fn the_rows_as_they_are() {
    let (mut view, _dir) = viewer();
    assert_rows(&body(&mut view), PINNED_ROWS);
}

#[test]
fn a_search_marks_the_text_of_the_rows_and_nothing_before_it() {
    let (mut view, _dir) = viewer();
    ok(
        &mut view,
        "search.start",
        json!({ "pattern": "a|w|x", "mode": "regex" }),
    );
    ok(&mut view, "search.accept", json!({}));
    assert_rows(&reversed(&mut view), PINNED_MARKS);
}

/// A click and a double click on each cell that the blocks drew before a row.
#[test]
fn a_click_before_the_text_of_a_row() {
    let (mut view, _dir) = viewer();
    let mut found = Vec::new();
    for word in ["w0", "w2", "x1"] {
        let (x, y) = cell(&mut view, word);
        for col in [1, 3, x - 2, x - 1] {
            view.front_end_mut().advance_clock(MULTI_CLICK_INTERVAL * 2);
            click(&mut view, col, y);
            let cursor = ok(&mut view, "view.cursor", json!({}));
            view.front_end_mut().advance_clock(Duration::from_millis(1));
            click(&mut view, col, y);
            let word_taken = selected(&mut view);
            found.push(format!(
                "{word} at {col}: line {}, row {}, {word_taken:?}",
                cursor["line"], cursor["index"]
            ));
            ok(&mut view, "sel.clear", json!({}));
        }
    }
    assert_rows(&found, PINNED_CLICKS);
}

#[test]
fn a_selection_of_rows() {
    let (mut view, _dir) = viewer();
    ok(&mut view, "view.cursor", json!({ "line": 4 }));
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    ok(&mut view, "view.cursor", json!({ "line": 5 }));
    let mut found = reversed(&mut view);
    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    found.push(format!("{:?}", copied().last()));
    assert_rows(&found, PINNED_ROW_SELECTION);
}

#[test]
fn a_selection_of_characters_from_before_the_text_of_a_row() {
    let (mut view, _dir) = viewer();
    let from = cell(&mut view, "w1");
    let from = (3, from.1);
    let to = cell(&mut view, "gamma");
    motion(&mut view, from, to);
    release(&mut view, from, to);
    let mut found = reversed(&mut view);
    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    found.push(format!("{:?}", copied().last()));
    assert_rows(&found, PINNED_CHAR_SELECTION);
}

/// The second block is as it was and keeps its rows.
#[test]
fn a_reload_shows_the_changed_rows_and_the_kept_ones() {
    let (mut view, dir) = viewer();
    let path = dir.path().join("doc.md");
    let path = path.to_str().unwrap();
    let changed = DOCUMENT.replace("w2 gamma\\\n", "w2 changed\\\nw2b added\\\n");
    std::fs::write(path, changed).unwrap();
    ok(&mut view, "doc.reload", json!({ "path": path }));
    view.draw().unwrap();
    assert_rows(&body(&mut view), PINNED_RELOADED);
}

const PINNED_ROWS: &str = r##"top
│ • │ ◦ ▪ • w0 alpha
│   │       w1 beta
│   │       w2 gamma
│   │       w3 delta iota kappa lambda
│   │       mu
between
│ • │ ◦ ▪ • x0
│   │       x1
│   │
│   │       ┌──────────────────────────┐
│   │       │ let first = "a line of c │
│   │       │ ode that is wider than t │
│   │       │ he window";              │
│   │       │                          │
"##;
const PINNED_MARKS: &str = r##"│ • │ ◦ ▪ • w0 alpha
            ^  ^   ^
│   │       w1 beta
            ^     ^
│   │       w2 gamma
            ^   ^  ^
│   │       w3 delta iota kappa lambda
            ^      ^    ^  ^  ^  ^   ^
between
   ^
│ • │ ◦ ▪ • x0
            ^
│   │       x1
            ^
│   │       │ let first = "a line of c │
                           ^
│   │       │ ode that is wider than t │
                    ^     ^       ^
│   │       │ he window";              │
                 ^    ^
"##;
const PINNED_CLICKS: &str = r"w0 at 1: line 3, row 2, None
w0 at 3: line 3, row 2, None
w0 at 11: line 3, row 2, None
w0 at 12: line 3, row 2, None
w2 at 1: line 5, row 4, None
w2 at 3: line 5, row 4, None
w2 at 11: line 5, row 4, None
w2 at 12: line 5, row 4, None
x1 at 1: line 11, row 11, None
x1 at 3: line 11, row 11, None
x1 at 11: line 11, row 11, None
x1 at 12: line 11, row 11, None
";
const PINNED_ROW_SELECTION: &str = r##"│   │       w1 beta
            ^^^^^^^
│   │       w2 gamma
            ^^^^^^^^
Some("w1 beta\\\nw2 gamma\\\n")
"##;
const PINNED_CHAR_SELECTION: &str = r##"│   │       w1 beta
            ^^^^^^^
│   │       w2 gamma
            ^^^^
Some("w1 beta\\\nw2 g")
"##;
const PINNED_RELOADED: &str = r##"top
│ • │ ◦ ▪ • w0 alpha
│   │       w1 beta
│   │       w2 changed
│   │       w2b added
│   │       w3 delta iota kappa lambda
│   │       mu
between
│ • │ ◦ ▪ • x0
│   │       x1
│   │
│   │       ┌──────────────────────────┐
│   │       │ let first = "a line of c │
│   │       │ ode that is wider than t │
│   │       │ he window";              │
"##;
