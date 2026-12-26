//! Shared by the tests of a results document that is not wrapped: a list
//! of `search.filter_lines` and one of `search.tree` with entries wider
//! than the view, and readers for how their rows are drawn.
//!
//! Without wrapping each entry is one row, cut at the right edge. As in
//! a source or text document, scrolling sideways moves the rows that are
//! wider than the view; the others stay where they are.
#![allow(dead_code)]

pub use crate::empty_entry_common::*;
use pathlamp_core::Session;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The rows of the document at [`HEIGHT`]: all but the breadcrumbs and
/// the status line.
pub const BODY: usize = HEIGHT as usize - 2;

/// 78 columns of words.
pub const LONG: &str =
    "alpha bravo charlie delta echo foxtrot golf hotel india juliett kilo lima mike";

/// The file the list is filtered from. Its entries, of [`PATTERN`], are
/// lines 1, 2, 3, 5 and 6: entry 2 is empty, entries 3 and 5 are wider
/// than the view.
pub fn text() -> String {
    format!("zz one\n\nzz {LONG} zz\nskip\n   zz indented\nzz {LONG}\n")
}

pub const PATTERN: &str = "^$|zz";

/// The line of the file each entry is of.
pub const FILE_LINES: [u64; 5] = [1, 2, 3, 5, 6];

/// The text of each entry.
pub fn entries() -> Vec<String> {
    let file = text();
    let lines: Vec<&str> = file.lines().collect();
    FILE_LINES
        .iter()
        .map(|&line| lines[usize::try_from(line - 1).unwrap()].to_owned())
        .collect()
}

/// The list, wrapped as it starts.
pub fn listed() -> (EventLoop, TempDir) {
    filtered(&text(), PATTERN, WIDTH, HEIGHT)
}

/// The list without wrapping, scrolled `offset` columns sideways, its
/// rows checked.
pub fn unwrapped(offset: usize) -> (EventLoop, TempDir) {
    let (mut view, dir) = listed();
    cut(&mut view);
    scroll_to(&mut view, offset);
    assert_eq!(body(&mut view), shown(&entries(), offset), "the premise");
    (view, dir)
}

/// `view.wrap enabled=false`, which must say so.
pub fn cut(view: &mut EventLoop) {
    let answer = ok(view, "view.wrap", json!({ "enabled": false }));
    assert_eq!(answer, document(false));
}

/// The answer of `view.wrap` for the whole document.
pub fn document(enabled: bool) -> Value {
    json!({ "kind": "document", "enabled": enabled })
}

/// Scrolls sideways to `offset`, which the list must reach.
pub fn scroll_to(view: &mut EventLoop, offset: usize) {
    let answer = ok(view, "view.hscroll", json!({ "offset": offset }));
    assert_eq!(answer["offset"], offset, "the list scrolls sideways");
}

/// The rows of the document as drawn, without trailing blanks.
pub fn body(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1]
        .iter()
        .map(|row| row.trim_end().to_owned())
        .collect()
}

/// The rows of `lines` cut to the view, one row each, scrolled `offset`
/// columns, with blank rows below down to [`BODY`].
pub fn shown(lines: &[String], offset: usize) -> Vec<String> {
    let width = usize::from(WIDTH);
    let mut rows: Vec<String> = lines
        .iter()
        .map(|line| {
            let from = if line.chars().count() > width {
                offset
            } else {
                0
            };
            let row: String = line.chars().skip(from).take(width).collect();
            row.trim_end().to_owned()
        })
        .collect();
    rows.resize(BODY, String::new());
    rows
}

/// A project of two files to search: `a.txt` holds [`text`], `b.txt` one
/// long line.
pub fn project() -> TempDir {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-results-unwrapped-")
        .tempdir()
        .unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::write(dir.path().join("a.txt"), text()).unwrap();
    std::fs::write(dir.path().join("b.txt"), format!("zz {LONG}\n")).unwrap();
    dir
}

/// The rows of the list of `search.tree` for `zz` in [`project`].
pub fn tree_entries() -> Vec<String> {
    [
        "a.txt".to_owned(),
        "  1: zz one".to_owned(),
        format!("  3: zz {LONG} zz"),
        "  5:    zz indented".to_owned(),
        format!("  6: zz {LONG}"),
        "b.txt".to_owned(),
        format!("  1: zz {LONG}"),
    ]
    .to_vec()
}

/// The file and line each entry of [`tree_entries`] leads to; a heading
/// leads to the start of its file.
pub const TREE_TARGETS: [(&str, u64); 7] = [
    ("a.txt", 1),
    ("a.txt", 1),
    ("a.txt", 3),
    ("a.txt", 5),
    ("a.txt", 6),
    ("b.txt", 1),
    ("b.txt", 1),
];

/// A viewer on the finished list of `search.tree` in [`project`].
pub fn tree_listed() -> (EventLoop, TempDir) {
    let dir = project();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), size);
    let finished = view
        .session_mut()
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    view.open(
        root.join("a.txt").to_str().unwrap(),
        pathlamp_layout::Glyphs::Unicode,
    )
    .unwrap();
    ok(
        &mut view,
        "search.tree",
        json!({ "pattern": "zz", "path": root }),
    );
    while finished.try_recv().is_err() {
        view.turn().unwrap();
    }
    ok(&mut view, "view.info", json!({}));
    view.draw().unwrap();
    (view, dir)
}
