//! A wrapped folder pane uses the room each entry has (tui 12,
//! dir-wrap-depth): with a folder four levels deep open and the pane
//! wrapped (`view.wrap`), each name wraps at the room of its own row,
//! the listing's width less the marker, the fold column and its own
//! indent. A deep entry no longer makes a top-level name wrap early;
//! the deep entry's long name still wraps, hanging under its own first
//! column, and nothing is clipped.
//!
//! The viewer is 80 columns by 15 rows; the pane takes the first 32
//! columns, 31 of them for the listing, below its title row. The
//! fixture's root lists `one/` (holding `two/three/` and, a level
//! down, a name of 26 columns), `a.txt` and a name of 28 columns.

mod mouse_common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use codeless_tui::{EventLoop, Size};
use mouse_common::*;
use serde_json::json;

const SIZE: Size = Size {
    width: 80,
    height: 15,
};

/// The columns of the pane's listing.
const ROOM: usize = 31;

/// The column a name at the top level starts at: the marker and the two
/// of the fold glyph (or the blanks of a file) before it.
const TOP_LEVEL: usize = 3;

/// A top-level name exactly as wide as its row's room: 31 less 3.
const TOP: &str = "top-level-name-that-fits.txt";
/// A name a level down exactly as wide as its row's room: 31 less 5.
const MID: &str = "mid-level-name-fits-ok.txt";
/// A name three levels down, wider than its row's room (31 less 9).
const DEEP: &str = "deeply-nested-name-that-is-far-too-long.txt";

/// A fresh copy of the fixture tree; its root, canonical.
fn tree() -> PathBuf {
    static TREES: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "codeless-tui-dir-wrap-depth-{}-{}",
        std::process::id(),
        TREES.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("one/two/three")).unwrap();
    std::fs::write(root.join("one/two/three").join(DEEP), "deep\n").unwrap();
    std::fs::write(root.join("one").join(MID), "mid\n").unwrap();
    std::fs::write(root.join("a.txt"), "The file a.\n").unwrap();
    std::fs::write(root.join(TOP), "top\n").unwrap();
    std::fs::canonicalize(root).unwrap()
}

fn path_of(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

/// The viewer on `a.txt` with the directory pane open and focused,
/// `one/two/three/` open, and the pane wrapped.
fn deep_and_wrapped(root: &Path) -> EventLoop {
    let mut view = viewing_path(&root.join("a.txt"), SIZE, true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(focus(&mut view), "dir");
    for folder in ["one", "one/two", "one/two/three"] {
        ok(
            &mut view,
            "dir.expand",
            json!({"path": path_of(&root.join(folder))}),
        );
    }
    ok(&mut view, "view.wrap", json!({}));
    view
}

/// The pane's listing as drawn: the rows below the breadcrumbs bar and
/// the pane's title, each its first [`ROOM`] columns with the trailing
/// blanks trimmed.
fn rows(view: &mut EventLoop) -> Vec<String> {
    screen(view)
        .iter()
        .skip(2)
        .take(12)
        .map(|row| {
            let row: String = row.chars().take(ROOM).collect();
            row.trim_end().to_owned()
        })
        .collect()
}

/// What `row` shows from column `column` on.
fn from(row: &str, column: usize) -> String {
    row.chars().skip(column).collect()
}

/// The row that shows `name` whole from `column` on, as one row.
fn one_row(rows: &[String], name: &str, column: usize) -> usize {
    let found: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| from(row, column) == name)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "{name:?} whole on one row at column {column}: {rows:#?}"
    );
    found[0]
}

/// Where `name` is drawn wrapped: the index of its first row in `rows`
/// and how many rows it takes (two or more). The first row has the name's
/// start at `column`; each following row is blank up to `column` and
/// goes on with the name exactly there; the pieces joined are the whole
/// name.
fn wrapped(rows: &[String], name: &str, column: usize) -> (usize, usize) {
    for (at, row) in rows.iter().enumerate() {
        let head = from(row, column);
        if head.is_empty() || head.starts_with(' ') || head == name || !name.starts_with(&head) {
            continue;
        }
        let mut joined = head;
        let mut next = at + 1;
        while joined.len() < name.len() && next < rows.len() {
            let lead: String = rows[next].chars().take(column).collect();
            let part = from(&rows[next], column);
            if !lead.trim().is_empty() || part.is_empty() || part.starts_with(' ') {
                break;
            }
            joined.push_str(&part);
            next += 1;
        }
        if joined == name {
            return (at, next - at);
        }
    }
    panic!("{name:?} is not wrapped with its rows hanging at column {column}: {rows:#?}");
}

// ----- AC1: each name wraps at the room of its own row

#[test]
fn a_top_level_name_that_fits_its_row_is_one_row_with_a_deep_folder_open() {
    let root = tree();
    let mut view = deep_and_wrapped(&root);

    let shown = rows(&mut view);

    let top = one_row(&shown, TOP, TOP_LEVEL);
    assert!(
        shown[top - 1].contains("a.txt"),
        "a.txt right above it: {shown:#?}"
    );
}

#[test]
fn a_name_a_level_down_that_fits_its_row_is_one_row_with_a_deep_folder_open() {
    let root = tree();
    let mut view = deep_and_wrapped(&root);

    let shown = rows(&mut view);

    one_row(&shown, MID, TOP_LEVEL + 2);
}

#[test]
fn the_deep_entrys_long_name_wraps_hanging_under_its_own_first_column() {
    let root = tree();
    let mut view = deep_and_wrapped(&root);

    let shown = rows(&mut view);

    let (at, taken) = wrapped(&shown, DEEP, TOP_LEVEL + 2 * 3);
    assert!(taken >= 2, "{shown:#?}");
    assert!(shown[at - 1].contains("three/"), "{shown:#?}");
    assert!(
        shown[at + taken].contains(MID),
        "the next entry right after the deep name's rows: {shown:#?}"
    );
    assert!(
        shown.iter().all(|row| !row.contains('…')),
        "nothing cut: {shown:#?}"
    );
}
