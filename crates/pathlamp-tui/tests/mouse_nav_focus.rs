//! The mouse and the focus, where `mouse_nav.rs` is silent. The choices
//! made here, each the mouse form of what the keyboard does:
//!
//! * A click in the document while a pane has focus gives the focus to
//!   the document (`pane.focus name=document`) and then does what a
//!   click there does: a click focuses what it is on, in the document
//!   as in a pane.
//! * A wheel tick over the focused pane is that pane's `j` or `k`, in
//!   the table of contents and the history pane as in the directory
//!   pane. Over the document while the directory pane shows the current
//!   directory it does nothing: `view.scroll` would move the listing,
//!   which is not under the pointer.
//! * A click on an entry of a directory listing the pane no longer
//!   shows once it has focus (the document moved to another directory
//!   since) only focuses the pane.
//! * A wheel tick does nothing while the link hints are showing, and
//!   while a selection is active it scrolls a line and leaves it.
//! * A click on a link that leads nowhere shows what `enter` on that
//!   link does, the cursor on its line, but leaves no link chosen: the
//!   click moved the cursor.

mod mouse_common;

use std::path::{Path, PathBuf};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

fn size() -> Size {
    Size {
        width: 80,
        height: 15,
    }
}

/// `alpha/x.md`, `beta/inner.md`, `a.md` (with a link to `b.md`),
/// `b.md` and `long.txt`.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-mouse-nav-focus-")
        .tempdir()
        .unwrap();
    let root = tmp.path();
    for (dir, name) in [("alpha", "x.md"), ("beta", "inner.md")] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join(name), format!("# {name}\n\ninside\n")).unwrap();
    }
    std::fs::write(
        root.join("a.md"),
        "# A\n\nThe file a.\n\nGo to [the other](b.md) or [nowhere](missing.md).\n\nlast words\n",
    )
    .unwrap();
    std::fs::write(root.join("b.md"), "# B\n\nThe file b.\n").unwrap();
    // `beta` lists more than the root does, so that a line of the
    // root's listing is another entry in `beta`'s.
    for name in ["p.md", "q.md", "r.md", "s.md", "t.md", "u.md"] {
        std::fs::write(root.join("beta").join(name), "# x\n").unwrap();
    }
    let long: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    std::fs::write(root.join("long.txt"), long).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    (tmp, root)
}

fn with_pane(path: &Path, pane: &str) -> EventLoop {
    let mut view = viewing_path(path, size(), true);
    ok(&mut view, "pane.toggle", json!({"name": pane}));
    assert_eq!(focus(&mut view), pane);
    view
}

// ----- a click in the document while a pane has focus

#[test]
fn a_click_in_the_document_while_the_toc_has_focus_focuses_the_document_and_places_the_cursor() {
    let (_tmp, root) = tree();
    let mut view = with_pane(&root.join("a.md"), "toc");
    let (col, row) = cell_of(&mut view, "last words", 2);
    assert!(col > 32, "in the document");

    click(&mut view, col, row);

    let mut twin = with_pane(&root.join("a.md"), "toc");
    ok(&mut twin, "pane.focus", json!({"name": "document"}));
    ok(&mut twin, "view.cursor", json!({"line": 7}));
    assert_eq!(focus(&mut view), "document");
    assert_eq!(cursor(&mut view), 7);
    assert_eq!(state(&mut view), state(&mut twin));
}

#[test]
fn a_click_in_the_document_while_the_directory_pane_has_focus_goes_back_to_the_file() {
    let (_tmp, root) = tree();
    let mut view = with_pane(&root.join("a.md"), "dir");
    assert_ne!(current(&mut view), "a.md", "the directory is current");
    let (col, row) = cell_of(&mut view, "last words", 2);
    assert!(col > 32, "in the document");

    click(&mut view, col, row);

    let mut twin = with_pane(&root.join("a.md"), "dir");
    ok(&mut twin, "pane.focus", json!({"name": "document"}));
    ok(&mut twin, "view.cursor", json!({"line": 7}));
    assert_eq!(focus(&mut view), "document");
    assert_eq!(current(&mut view), "a.md");
    assert_eq!(cursor(&mut view), 7);
    assert_eq!(state(&mut view), state(&mut twin));
}

#[test]
fn a_click_on_a_link_in_the_document_while_the_directory_pane_has_focus_follows_the_link() {
    let (_tmp, root) = tree();
    let mut view = with_pane(&root.join("a.md"), "dir");
    let (col, row) = cell_of(&mut view, "the other", 2);

    click(&mut view, col, row);

    assert_eq!(current(&mut view), "b.md");
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn a_click_in_an_empty_document_area_while_the_directory_pane_has_it_all_does_nothing() {
    // Started on a directory and the pane focused: the area is empty. A
    // row that shows no line does nothing, and so the focus stays too.
    let (_tmp, root) = tree();
    let mut view = viewing_path(&root, size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    let before = (focus(&mut view), cursor(&mut view), current(&mut view));

    click(&mut view, 50, 5);

    assert_eq!(
        (focus(&mut view), cursor(&mut view), current(&mut view)),
        before
    );
    // The same click, with a file in the area, focuses the document.
    let mut with = with_pane(&root.join("a.md"), "dir");
    click(&mut with, 50, 5);
    assert_eq!(focus(&mut with), "document");
}

// ----- a click on a listing the pane no longer shows

#[test]
fn a_click_on_a_directory_pane_that_shows_another_directory_once_focused_only_focuses_it() {
    let (_tmp, root) = tree();
    let gone_stale = |view: &mut EventLoop| {
        ok(view, "pane.focus", json!({"name": "document"}));
        ok(
            view,
            "nav.goto",
            json!({"path": root.join("beta/inner.md")}),
        );
        assert_eq!(focus(view), "document");
    };
    let mut view = with_pane(&root.join("a.md"), "dir");
    gone_stale(&mut view);
    let (col, row) = cell_of(&mut view, "long.txt", 1);
    assert!(col < 32, "the pane still lists the first directory");

    click(&mut view, col, row);

    let mut twin = with_pane(&root.join("a.md"), "dir");
    gone_stale(&mut twin);
    ok(&mut twin, "pane.focus", json!({"name": "dir"}));
    assert_eq!(focus(&mut view), "dir");
    assert_eq!(state(&mut view), state(&mut twin));
    // The cursor is on the file the document shows, the first of
    // `beta`'s listing, as focusing the pane puts it: not on the line
    // the clicked row had in the old listing.
    assert_ne!(u64::from(row) - 2, 1, "the clicked row was another line");
    assert_eq!(cursor(&mut view), 1);
}

// ----- the wheel over the focused pane

#[test]
fn a_wheel_tick_over_the_focused_toc_pane_is_its_j_and_k() {
    let text: String = (1..=12).map(|n| format!("# H{n}\n\ntext\n\n")).collect();
    let (_tmp, path) = file("many.md", &text);
    let mut view = with_pane(&path, "toc");
    let mut twin = with_pane(&path, "toc");

    wheel(&mut view, true, 5, 6);
    wheel(&mut view, true, 5, 6);
    key(&mut twin, "j");
    key(&mut twin, "j");
    assert_eq!(cursor(&mut view), 9, "two headings on");
    assert_eq!(state(&mut view), state(&mut twin));

    wheel(&mut view, false, 5, 6);
    key(&mut twin, "k");
    assert_eq!(cursor(&mut view), 5);
    assert_eq!(state(&mut view), state(&mut twin));
    assert_eq!(focus(&mut view), "toc");
}

fn history_of_three(root: &Path) -> EventLoop {
    let mut view = viewing_path(&root.join("a.md"), size(), true);
    ok(&mut view, "nav.goto", json!({"path": root.join("b.md")}));
    ok(
        &mut view,
        "nav.goto",
        json!({"path": root.join("long.txt")}),
    );
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    ok(&mut view, "pane.move", json!({"index": 1}));
    view
}

/// Where the history pane's cursor is: `pane.move` by no entries.
fn history_cursor(view: &mut EventLoop) -> u64 {
    ok(view, "pane.move", json!({"direction": "next", "count": 0}))["index"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_wheel_tick_over_the_focused_history_pane_is_its_j_and_k() {
    let (_tmp, root) = tree();
    let mut view = history_of_three(&root);
    let mut twin = history_of_three(&root);
    assert_eq!(history_cursor(&mut view), 1);

    wheel(&mut view, true, 5, 6);
    key(&mut twin, "j");
    assert_eq!(history_cursor(&mut view), 2, "one entry on");
    assert_eq!(state(&mut view), state(&mut twin));

    wheel(&mut view, false, 5, 6);
    wheel(&mut view, false, 5, 6);
    key(&mut twin, "k");
    key(&mut twin, "k");
    assert_eq!(history_cursor(&mut view), 0);
    assert_eq!(state(&mut view), state(&mut twin));
    assert_eq!(focus(&mut view), "history");
    assert_eq!(current(&mut view), "long.txt", "nothing was opened");
}

#[test]
fn a_wheel_tick_over_the_document_while_the_directory_pane_has_focus_does_nothing() {
    let (_tmp, root) = tree();
    let mut view = with_pane(&root.join("a.md"), "dir");
    let before = state(&mut view);

    // Each tick by itself: the listing's cursor has room both ways.
    wheel(&mut view, true, 50, 6);
    assert_eq!(state(&mut view), before, "a tick down");
    wheel(&mut view, false, 50, 6);
    assert_eq!(state(&mut view), before, "a tick up");
    // Over the pane the same tick moves the listing's cursor.
    wheel(&mut view, true, 5, 6);
    assert_ne!(state(&mut view), before);
}

// ----- the wheel in the modal states `mouse_nav.rs` leaves open

#[test]
fn a_wheel_tick_does_nothing_while_the_hints_are_showing() {
    let (_tmp, root) = tree();
    let mut view = viewing_path(&root.join("a.md"), size(), true);
    wheel(&mut view, true, 10, 5);
    assert_eq!(cursor(&mut view), 2, "with nothing open it scrolls");
    wheel(&mut view, false, 10, 5);

    key(&mut view, "f");
    let open = state(&mut view);
    wheel(&mut view, true, 10, 5);
    wheel(&mut view, false, 10, 5);
    assert_eq!(state(&mut view), open);
    key(&mut view, "esc");
    assert_ne!(state(&mut view), open, "the hints were showing");
}

#[test]
fn a_wheel_tick_while_a_selection_is_active_scrolls_a_line_and_leaves_it() {
    let (_tmp, root) = tree();
    let path = root.join("long.txt");
    let mut view = viewing_path(&path, size(), true);
    let mut twin = viewing_path(&path, size(), true);
    // A selection outside the cursor mode, as a drag makes it:
    // `sel.start` would enter the mode, where `j` is the row (P48).
    let range = json!({"start": {"offset": 0}, "end": {"offset": 3}});
    for each in [&mut view, &mut twin] {
        ok(each, "sel.set", json!({ "range": range }));
    }
    let started = ok(&mut view, "sel.get", json!({}));

    wheel(&mut view, true, 10, 5);
    key(&mut twin, "j");

    let selected = ok(&mut view, "sel.get", json!({}));
    assert_eq!(selected, started, "the selection stayed");
    assert_ne!(ok(&mut twin, "sel.get", json!({})), started);
    // The text scrolls at once: the cursor stays with what is selected, and
    // has no margin to walk to first.
    assert_eq!(ok(&mut view, "view.info", json!({}))["top"], 1);
}

// ----- a click on a link that leads nowhere is enter on that link

#[test]
fn a_click_on_a_link_whose_target_is_missing_shows_what_enter_does_and_chooses_nothing() {
    let (_tmp, root) = tree();
    let path = root.join("a.md");
    let mut twin = viewing_path(&path, size(), true);
    for _ in 0..2 {
        ok(
            &mut twin,
            "view.goto",
            json!({"target": "link", "direction": "next"}),
        );
    }
    key(&mut twin, "enter");
    assert_eq!(cursor(&mut twin), 5, "the link's line");

    let mut view = viewing_path(&path, size(), true);
    let (col, row) = cell_of(&mut view, "nowhere", 1);
    click(&mut view, col, row);

    let mut expected = state(&mut twin);
    assert_eq!(expected["panes"]["context"], "link", "premise");
    expected["panes"]["context"] = json!("document");
    assert_eq!(state(&mut view), expected);
    let error = dispatch(&mut view, "view.follow", json!({})).expect_err("no link is chosen");
    assert_eq!(error["data"]["kind"], "view.no_link", "{error}");
}
