//! Comparisons `mouse_nav.rs` makes that cannot hold as it makes them,
//! made so that they can: the viewer after the mouse event against a
//! twin that was given the command or the key.
//!
//! * The twins of the history pane and of the directory pane's cursor
//!   command are built there in a directory of their own, so the paths
//!   in `doc.info`, `nav.history` and the status row differ whatever a
//!   click does. Here both viewers are on the same files.
//! * The click while the hints are showing looks for the link's text on
//!   the screen after the hints were opened, where the hint's label
//!   covers its first cell. Here the cell is found before.
//! * A wheel tick is `j`, and `j` at the top of a file longer than the
//!   screen scrolls a line and brings the cursor inside the scroll
//!   margin: the top line moves by one, the cursor from line 1 to 4.
//!   The cursor is on line 2 after one tick only where nothing can
//!   scroll.

mod mouse_common;

use std::path::{Path, PathBuf};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

fn panes_size() -> Size {
    Size {
        width: 80,
        height: 15,
    }
}

/// `f1.txt` to `f5.txt` in a fresh directory, 60 rows each.
fn five_files() -> (tempfile::TempDir, Vec<PathBuf>) {
    let tmp = workdir();
    let text: String = (1..=60).map(|n| format!("row {n}\n")).collect();
    let paths = (1..=5)
        .map(|n| {
            let path = tmp.path().join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path
        })
        .collect();
    (tmp, paths)
}

/// The history pane of `mouse_nav.rs`, on `paths`: five entries, each
/// file at another line, the pane open and the document focused.
fn history_pane(paths: &[PathBuf]) -> EventLoop {
    let mut view = viewing_path(&paths[0], panes_size(), true);
    for (n, path) in paths.iter().enumerate() {
        let line = 10 * (n + 1);
        if n > 0 {
            ok(&mut view, "nav.goto", json!({"path": path, "line": line}));
        }
        ok(
            &mut view,
            "nav.update",
            json!({"line": line, "top_line": line - 1}),
        );
    }
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    view
}

/// Where the history pane's cursor is: `pane.move` by no entries.
fn history_cursor(view: &mut EventLoop) -> u64 {
    ok(view, "pane.move", json!({"direction": "next", "count": 0}))["index"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_click_on_a_history_entry_is_pane_focus_and_pane_move_to_it_and_opens_nothing() {
    let (_tmp, paths) = five_files();
    let mut twin = history_pane(&paths);
    ok(&mut twin, "pane.focus", json!({"name": "history"}));
    ok(&mut twin, "pane.move", json!({"index": 1}));

    let mut view = history_pane(&paths);
    let before = ok(&mut view, "nav.history", json!({}));
    let (col, row) = cell_of(&mut view, "f2.txt", 1);
    assert!(col < 32);
    click(&mut view, col, row);

    assert_eq!(focus(&mut view), "history");
    assert_eq!(ok(&mut view, "nav.history", json!({})), before);
    assert_eq!(current(&mut view), "f5.txt", "nothing was opened");
    assert_eq!(state(&mut view), state(&mut twin));
    assert_eq!(history_cursor(&mut view), 1, "the pane's cursor is on it");
    key(&mut view, "enter");
    assert_eq!(current(&mut view), "f2.txt", "enter opens what was clicked");
}

#[test]
fn a_click_on_another_history_entry_in_the_focused_pane_moves_its_cursor_there() {
    let (_tmp, paths) = five_files();
    let mut view = history_pane(&paths);
    ok(&mut view, "pane.focus", json!({"name": "history"}));
    assert_eq!(history_cursor(&mut view), 4);
    let (col, row) = cell_of(&mut view, "f4.txt", 1);

    click(&mut view, col, row);

    assert_eq!(history_cursor(&mut view), 3);
    assert_eq!(focus(&mut view), "history");
    assert_eq!(current(&mut view), "f5.txt");
}

/// A directory with `a.md`, `b.md` and `long.txt`.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let tmp = workdir();
    std::fs::write(tmp.path().join("a.md"), "# A\n\nThe file a.\n").unwrap();
    std::fs::write(tmp.path().join("b.md"), "# B\n\nThe file b.\n").unwrap();
    let long: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    std::fs::write(tmp.path().join("long.txt"), long).unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    (tmp, root)
}

fn dir_pane_beside_a(root: &Path) -> EventLoop {
    let mut view = viewing_path(&root.join("a.md"), panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    view
}

#[test]
fn a_click_on_a_directory_entry_is_pane_focus_and_view_cursor_on_its_line() {
    let (_tmp, root) = tree();
    let mut clicked = dir_pane_beside_a(&root);
    let (col, row) = cell_of(&mut clicked, "long.txt", 0);
    assert!(col < 32, "in the pane");
    let line = u64::from(row) - 2;
    click(&mut clicked, col, row);

    let mut twin = dir_pane_beside_a(&root);
    ok(&mut twin, "pane.focus", json!({"name": "dir"}));
    ok(&mut twin, "view.cursor", json!({"line": line}));

    assert_eq!(focus(&mut clicked), "dir");
    assert_eq!(cursor(&mut clicked), line);
    assert_eq!(state(&mut clicked), state(&mut twin));
}

const DOC: &str = "\
# Title

Go to [the other](other.md) now.

a plain paragraph here
";

#[test]
fn a_click_on_the_cells_of_a_link_or_of_text_does_nothing_while_the_hints_are_showing() {
    let (_tmp, path) = file("doc.md", DOC);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut view = viewing_path(&path, size, true);
    let link = cell_of(&mut view, "the other", 1);
    let plain = cell_of(&mut view, "plain", 1);

    key(&mut view, "f");
    let open = state(&mut view);
    click(&mut view, plain.0, plain.1);
    assert_eq!(state(&mut view), open, "no cursor move");
    click(&mut view, link.0, link.1);
    click(&mut view, link.0 - 1, link.1);
    assert_eq!(state(&mut view), open, "no follow, and the hints stay");

    key(&mut view, "esc");
    assert_ne!(state(&mut view), open, "the hints were showing");
    click(&mut view, link.0, link.1);
    assert_eq!(current(&mut view), "other.md", "without them it follows");
}

fn long_text() -> (tempfile::TempDir, PathBuf) {
    let text: String = (1..=80).map(|n| format!("line {n}\n")).collect();
    file("long.txt", &text)
}

#[test]
fn a_wheel_tick_moves_the_top_line_by_the_one_line_j_moves_it() {
    let (_tmp, path) = long_text();
    let size = Size {
        width: 40,
        height: 20,
    };
    let mut view = viewing_path(&path, size, true);
    let mut keyed = viewing_path(&path, size, true);
    assert_eq!((top(&mut view), cursor(&mut view)), (0, 1));

    // The first two ticks walk the cursor to the scroll margin.
    for _ in 0..2 {
        wheel(&mut view, true, 5, 5);
        key(&mut keyed, "j");
    }
    assert_eq!((top(&mut view), cursor(&mut view)), (0, 3));
    for ticks in 1..=3 {
        wheel(&mut view, true, 5, 5);
        key(&mut keyed, "j");
        assert_eq!(top(&mut view), ticks, "one line a tick");
        assert_eq!(state(&mut view), state(&mut keyed));
    }
    // The cursor rode along on its row inside the scroll margin.
    assert_eq!(cursor(&mut view), 6);

    wheel(&mut view, false, 5, 5);
    key(&mut keyed, "k");
    assert_eq!(top(&mut view), 2);
    assert_eq!(state(&mut view), state(&mut keyed));
}

#[test]
fn a_wheel_tick_where_nothing_can_scroll_moves_the_cursor_a_line_as_j_does() {
    let (_tmp, path) = file("doc.md", DOC);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut view = viewing_path(&path, size, true);
    wheel(&mut view, true, 5, 5);
    assert_eq!((top(&mut view), cursor(&mut view)), (0, 2));
    wheel(&mut view, false, 5, 5);
    assert_eq!((top(&mut view), cursor(&mut view)), (0, 1));
}

#[test]
fn the_wheel_does_nothing_while_the_prompt_is_open_and_scrolls_once_it_is_closed() {
    let (_tmp, path) = long_text();
    let size = Size {
        width: 40,
        height: 20,
    };
    let mut view = viewing_path(&path, size, true);
    key(&mut view, "/");
    let open = state(&mut view);
    wheel(&mut view, true, 5, 5);
    wheel(&mut view, false, 5, 5);
    assert_eq!(state(&mut view), open);
    key(&mut view, "esc");
    // The first two ticks walk the cursor to the scroll margin.
    wheel(&mut view, true, 5, 5);
    wheel(&mut view, true, 5, 5);
    assert_eq!(top(&mut view), 0);
    wheel(&mut view, true, 5, 5);
    assert_eq!(top(&mut view), 1, "with nothing open it scrolls");
}

#[test]
fn a_wheel_tick_over_the_document_beside_an_unfocused_pane_is_j_and_keeps_the_focus() {
    let (_tmp, root) = tree();
    let beside = |root: &Path| {
        let mut view = viewing_path(&root.join("long.txt"), panes_size(), true);
        ok(&mut view, "pane.toggle", json!({"name": "dir"}));
        ok(&mut view, "pane.focus", json!({"name": "document"}));
        view
    };
    let mut view = beside(&root);
    let mut keyed = beside(&root);
    // The first two ticks walk the cursor to the scroll margin.
    for _ in 0..2 {
        wheel(&mut view, true, 50, 6);
        key(&mut keyed, "j");
    }
    let before = top(&mut view);

    wheel(&mut view, true, 50, 6);
    key(&mut keyed, "j");

    assert_eq!(top(&mut view), before + 1);
    assert_eq!(focus(&mut view), "document");
    assert_eq!(state(&mut view), state(&mut keyed));
}
