//! Navigating with the mouse on the virtual client: a click on a link
//! follows it, a click elsewhere in the document places the cursor, a
//! click in a pane selects the entry and focuses the pane, a wheel tick
//! scrolls by the lines `j` and `k` do.
//!
//! The loop is fed `Event::Mouse` gestures with 1-based cells, as the
//! terminal reader will deliver them (`mouse_common`). Where the story
//! is silent these tests take the conservative reading; the choices are
//! named in the comments of the tests they decide.
//!
//! Every action a click or a wheel tick performs is a command (the
//! story's rule): a test that can compares the viewer after the mouse
//! event with a twin on the same file that was given the corresponding
//! command or key, and expects the same screen, view, session and
//! history.
//!
//! What does nothing today and must go on doing nothing (drags, other
//! buttons, a mouse that is released, clicks off the screen, any-motion
//! input) is in `mouse_nav_inert.rs`.

mod mouse_common;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DOC: &str = "\
# Title

Some words before the [link text that wraps across rows](other.md) and then more.

| a | b |
|---|---|
| [cell](other.md) | x |

See [web](https://example.com/x) and [gone](missing.md).

a plain paragraph here

short

end
";

/// The source line of the paragraph with the long link.
const WRAPPED: u64 = 3;
/// The source line of the table row with the link.
const TABLE_ROW: u64 = 7;
/// The source line of `a plain paragraph here`.
const PLAIN: u64 = 11;
/// The source line of `short`.
const SHORT: u64 = 13;

fn size() -> Size {
    Size {
        width: 40,
        height: 20,
    }
}

fn doc_path() -> (tempfile::TempDir, PathBuf) {
    file("doc.md", DOC)
}

fn viewer(path: &Path) -> EventLoop {
    viewing_path(path, size(), true)
}

/// The view after `link` (1 for the first on the screen) was focused
/// and `enter` pressed: what following it with the keyboard does.
fn followed_by_enter(path: &Path, link: usize) -> EventLoop {
    let mut twin = viewer(path);
    focus_link(&mut twin, link);
    key(&mut twin, "enter");
    twin
}

/// Focuses the `link`th link on the screen (1 is the first).
fn focus_link(view: &mut EventLoop, link: usize) {
    for _ in 0..link {
        ok(
            view,
            "view.goto",
            json!({"target": "link", "direction": "next"}),
        );
    }
}

// ----- 1. a click on a link follows it

#[test]
fn a_click_on_the_second_row_of_a_wrapped_link_follows_it() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    assert_eq!(current(&mut view), "doc.md");
    let (col, row) = cell_of(&mut view, "across", 1);
    assert_eq!(row, cell_of(&mut view, "link text", 0).1 + 1, "wrapped");

    click(&mut view, col, row);

    assert_eq!(current(&mut view), "other.md");
}

#[test]
fn a_click_on_the_first_and_the_last_cell_of_a_link_follows_it() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "link text", 0);
    click(&mut view, col, row);
    assert_eq!(current(&mut view), "other.md", "the first cell");

    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "rows", 3);
    click(&mut view, col, row);
    assert_eq!(current(&mut view), "other.md", "the last cell");
}

#[test]
fn a_click_one_cell_outside_a_link_does_not_follow_it() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "link text", 0);
    click(&mut view, col - 1, row);
    assert_eq!(current(&mut view), "doc.md", "the space before");
    assert_eq!(
        cursor(&mut view),
        WRAPPED,
        "a click that misses a link places the cursor"
    );

    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "rows", 4);
    click(&mut view, col, row);
    assert_eq!(current(&mut view), "doc.md", "the space after");
    assert_eq!(cursor(&mut view), WRAPPED);
}

#[test]
fn a_click_on_a_link_in_a_table_cell_follows_it() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "cell", 2);

    click(&mut view, col, row);

    assert_eq!(current(&mut view), "other.md");
}

#[test]
fn a_click_on_a_link_is_nav_follow_on_that_link() {
    let (_tmp, path) = doc_path();
    let mut clicked = viewer(&path);
    let (col, row) = cell_of(&mut clicked, "link text", 0);
    click(&mut clicked, col, row);

    let mut twin = viewer(&path);
    ok(&mut twin, "nav.follow", json!({"link": "l1"}));

    assert_eq!(current(&mut clicked), "other.md");
    assert_eq!(state(&mut clicked), state(&mut twin));
    ok(&mut clicked, "nav.back", json!({}));
    assert_eq!(
        current(&mut clicked),
        "doc.md",
        "the click is one history entry"
    );
}

#[test]
fn a_click_on_a_link_whose_target_is_missing_shows_the_error_enter_shows() {
    let (_tmp, path) = doc_path();
    let mut twin = followed_by_enter(&path, 4);
    let expected = status(&mut twin);
    assert_ne!(expected, status(&mut viewer(&path)), "enter shows an error");

    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "gone", 1);
    click(&mut view, col, row);

    assert_eq!(current(&mut view), "doc.md", "the view stays");
    assert_eq!(status(&mut view), expected);
}

// ----- an external link goes the way enter goes

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
    truncated: bool,
}

/// A test-only `clip.copy` that records the text, as in `yank.rs`.
fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            COPIED.with(|copied| copied.borrow_mut().push(params.text.clone()));
            Ok(Sent {
                bytes: params.text.len(),
                truncated: false,
            })
        },
    )
}

fn with_clip(path: &Path) -> EventLoop {
    COPIED.with(|copied| copied.borrow_mut().clear());
    let session = Session::with_extensions(&[pathlamp_tui::register, stand_in_clip_copy]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(true)), size());
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn copied() -> Vec<String> {
    COPIED.with(|copied| copied.borrow().clone())
}

#[test]
fn a_click_on_an_external_link_goes_the_way_enter_goes() {
    let (_tmp, path) = doc_path();
    let mut twin = with_clip(&path);
    focus_link(&mut twin, 3);
    key(&mut twin, "enter");
    let (expected_copies, expected_status) = (copied(), status(&mut twin));
    assert!(
        expected_status.contains("https://") || !expected_copies.is_empty(),
        "enter reports or copies the URL: {expected_status:?}"
    );

    let mut view = with_clip(&path);
    let (col, row) = cell_of(&mut view, "web", 1);
    click(&mut view, col, row);

    assert_eq!(
        current(&mut view),
        "doc.md",
        "an external URL opens nothing"
    );
    assert_eq!(copied(), expected_copies);
    assert_eq!(status(&mut view), expected_status);
}

// ----- 2. a click elsewhere places the cursor

#[test]
fn a_click_on_text_places_the_cursor_on_its_source_line_and_scrolls_nothing() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    let before = top(&mut view);
    let (col, row) = cell_of(&mut view, "plain", 3);

    click(&mut view, col, row);

    assert_eq!(cursor(&mut view), PLAIN);
    assert_eq!(top(&mut view), before);
    assert_eq!(current(&mut view), "doc.md");
    let mut twin = viewer(&path);
    ok(&mut twin, "view.cursor", json!({"line": PLAIN}));
    assert_eq!(
        state(&mut view),
        state(&mut twin),
        "a click is `view.cursor`"
    );
}

#[test]
fn a_click_on_the_second_row_of_a_wrapped_paragraph_maps_to_its_one_source_line() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "then more", 0);
    assert!(row > cell_of(&mut view, "Some words", 0).1, "wrapped");

    click(&mut view, col, row);

    assert_eq!(cursor(&mut view), WRAPPED);
}

#[test]
fn a_click_in_a_table_row_places_the_cursor_on_the_row_s_source_line() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    let (col, row) = cell_of(&mut view, "│ x", 2);
    click(&mut view, col, row);
    assert_eq!(cursor(&mut view), TABLE_ROW);
}

#[test]
fn a_click_on_blank_space_right_of_a_short_line_places_the_cursor_on_that_line() {
    // Decision: a cell with no source position of its own gets the line
    // of its row when the row shows a line.
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    let (_, row) = cell_of(&mut view, "short", 0);

    click(&mut view, 39, row);

    assert_eq!(cursor(&mut view), SHORT);
}

#[test]
fn a_click_on_a_heading_places_the_cursor_on_its_line() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    click(&mut view, 3, 2);
    assert_eq!(cursor(&mut view), 1);
    let (col, row) = cell_of(&mut view, "end", 0);
    click(&mut view, col, row);
    assert_eq!(cursor(&mut view), 15);
}

#[test]
fn a_click_on_the_line_number_gutter_places_the_cursor_on_that_line() {
    // Decision: the gutter is a cell with no source position; the row
    // shows a line, so the cursor goes there.
    let (_tmp, path) = file("code.md", "# Code\n\n```\nalpha\nbeta\ngamma\n```\n");
    let mut view = viewing_path(&path, size(), true);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.code_line_numbers"}),
    );
    let (text_col, row) = cell_of(&mut view, "beta", 0);
    assert!(text_col > 2, "there is a gutter left of the text");

    click(&mut view, 1, row);

    assert_eq!(cursor(&mut view), 5);
}

// ----- horizontal scroll and frozen regions

const TABLE: &str = "\
| [name-aaaa](other.md) | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| [row1-aaaa](other.md) | b1-bbbbbbbbbbb | [c1-link](third.md) | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |
";

fn wide() -> (EventLoop, tempfile::TempDir) {
    viewing_file(
        "wide.md",
        TABLE,
        Size {
            width: 40,
            height: 12,
        },
        true,
    )
}

#[test]
fn after_hscroll_a_click_on_the_cells_that_now_show_a_link_follows_it() {
    let (mut view, _tmp) = wide();
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    let (col, row) = cell_of(&mut view, "-link", 2);

    click(&mut view, col, row);

    assert_eq!(current(&mut view), "third.md");
}

#[test]
fn a_click_on_the_frozen_first_column_maps_to_that_column_s_text() {
    let (mut view, _tmp) = wide();
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    let (col, row) = cell_of(&mut view, "row1-aaaa", 2);

    click(&mut view, col, row);

    assert_eq!(
        current(&mut view),
        "other.md",
        "the link in the frozen column"
    );
}

#[test]
fn a_click_in_the_frozen_column_on_a_row_without_a_link_places_the_cursor_on_the_row() {
    let (mut view, _tmp) = wide();
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    let (col, row) = cell_of(&mut view, "row2-aaaa", 2);

    click(&mut view, col, row);

    assert_eq!(current(&mut view), "wide.md");
    assert_eq!(cursor(&mut view), 4);
}

// ----- 3. a click in a pane

const BETA: u64 = 2;
const A_MD: u64 = 4;
const B_MD: u64 = 5;
/// A fresh copy of the directory fixture of `dir_pane.rs`.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-mouse-nav-tree-")
        .tempdir()
        .unwrap();
    let root = tmp.path();
    for (dir, name) in [("alpha", "x.md"), ("beta", "inner.md"), ("gamma", "y.md")] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join(name), format!("# {name}\n")).unwrap();
    }
    std::fs::write(root.join("a.md"), "# A\n\nThe file a.\n").unwrap();
    std::fs::write(root.join("b.md"), "# B\n\nThe file b.\n").unwrap();
    let long: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    std::fs::write(root.join("long.txt"), long).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    (tmp, root)
}

fn panes_size() -> Size {
    Size {
        width: 80,
        height: 15,
    }
}

/// The viewer on `a.md` with the directory pane opened and focus given
/// back to the document: the pane keeps its listing.
fn dir_pane_beside_a() -> (EventLoop, tempfile::TempDir) {
    let (tmp, root) = tree();
    let mut view = viewing_path(&root.join("a.md"), panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    (view, tmp)
}

fn area_text(view: &mut EventLoop) -> String {
    screen(view)
        .iter()
        .skip(1)
        .take(13)
        .map(|row| row.chars().skip(32).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_click_on_a_directory_entry_moves_the_pane_cursor_there_and_focuses_the_pane() {
    let (mut view, _tmp) = dir_pane_beside_a();
    assert_eq!(focus(&mut view), "document");
    assert!(area_text(&mut view).contains("The file a."));
    let (col, row) = cell_of(&mut view, "b.md", 1);
    assert!(col < 32, "in the pane");

    click(&mut view, col, row);

    assert_eq!(focus(&mut view), "dir");
    assert_eq!(cursor(&mut view), B_MD);
    assert!(
        area_text(&mut view).contains("The file a."),
        "a click selects: the area keeps its document"
    );
}

#[test]
fn a_click_in_the_focused_directory_pane_moves_the_cursor_to_the_entry() {
    let (_tmp, root) = tree();
    let mut view = viewing_path(&root.join("a.md"), panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!((focus(&mut view), cursor(&mut view)), ("dir".into(), A_MD));
    let (col, row) = cell_of(&mut view, "beta/", 2);

    click(&mut view, col, row);

    assert_eq!((focus(&mut view), cursor(&mut view)), ("dir".into(), BETA));
}

const TOC_DOC: &str = "\
# One

intro

## Two

two text

### Three

three text

### Three B

three b text

## Four

four text

# Five

five text

#### Six

six text
";

fn toc_pane() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = viewing_file("toc.md", TOC_DOC, panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    (view, tmp)
}

#[test]
fn a_click_on_a_heading_in_the_toc_pane_makes_it_the_position_and_focuses_the_pane() {
    // Reference: the pane's own motions, `j j` in the focused pane.
    let (mut reference, _tmp) = toc_pane();
    ok(&mut reference, "pane.focus", json!({"name": "toc"}));
    ok(&mut reference, "keys.feed", json!({"keys": "j j"}));
    let expected = info(&mut reference);

    let (mut view, _tmp) = toc_pane();
    let (col, row) = cell_of(&mut view, "Three", 1);
    assert!(col < 32);
    click(&mut view, col, row);

    assert_eq!(focus(&mut view), "toc");
    let got = info(&mut view);
    assert_eq!(
        (got["top"].clone(), got["cursor"].clone()),
        (expected["top"].clone(), expected["cursor"].clone())
    );
    assert_ne!(got["cursor"], json!(1));
    assert!(
        screen(&mut view)
            .iter()
            .any(|row| row.starts_with(">") && row.contains("Three") && !row.contains("Three B")),
        "the heading is the selected one"
    );
    assert_eq!(current(&mut view), "toc.md");
}

// ----- 4. the wheel

fn long_text() -> (tempfile::TempDir, PathBuf) {
    let text: String = (1..=80).map(|n| format!("line {n}\n")).collect();
    file("long.txt", &text)
}

fn scrolled_like_keys(down: bool, ticks: usize, start_with: usize) -> (Value, Value) {
    let (_tmp, path) = long_text();
    let mut wheel_view = viewing_path(&path, size(), true);
    let mut key_view = viewing_path(&path, size(), true);
    presses(&mut wheel_view, "j", start_with);
    presses(&mut key_view, "j", start_with);
    for _ in 0..ticks {
        wheel(&mut wheel_view, down, 10, 8);
    }
    presses(&mut key_view, if down { "j" } else { "k" }, ticks);
    assert_ne!(info(&mut wheel_view), json!(null));
    (state(&mut wheel_view), state(&mut key_view))
}

#[test]
fn a_wheel_tick_down_scrolls_by_what_one_j_does() {
    let (wheeled, keyed) = scrolled_like_keys(true, 1, 0);
    assert_eq!(wheeled, keyed);
    assert_ne!(wheeled["view"]["cursor"], json!(1), "it moved");
}

#[test]
fn a_wheel_tick_up_scrolls_by_what_one_k_does() {
    let (wheeled, keyed) = scrolled_like_keys(false, 1, 20);
    assert_eq!(wheeled, keyed);
}

#[test]
fn three_ticks_are_three_keys() {
    let (down, keyed_down) = scrolled_like_keys(true, 3, 0);
    assert_eq!(down, keyed_down);
    let (up, keyed_up) = scrolled_like_keys(false, 3, 20);
    assert_eq!(up, keyed_up);
}

#[test]
fn a_wheel_tick_is_view_scroll_by_a_line() {
    let (_tmp, path) = long_text();
    let mut wheeled = viewing_path(&path, size(), true);
    wheel(&mut wheeled, true, 5, 5);
    let mut twin = viewing_path(&path, size(), true);
    ok(
        &mut twin,
        "view.scroll",
        json!({"unit": "line", "count": 1}),
    );
    assert_eq!(state(&mut wheeled), state(&mut twin));
}

#[test]
fn a_wheel_tick_over_the_document_beside_a_pane_scrolls_the_document_and_keeps_the_focus() {
    let (_tmp, root) = tree();
    let path = root.join("long.txt");
    let mut view = viewing_path(&path, panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    let before = cursor(&mut view);

    wheel(&mut view, true, 50, 6);

    assert_ne!(cursor(&mut view), before);
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn a_wheel_tick_over_the_focused_directory_pane_moves_its_cursor_as_j_does() {
    // Decision: the wheel scrolls the thing under the pointer; the
    // directory pane's cursor is the session cursor (`j` moves it).
    let (_tmp, root) = tree();
    let mut view = viewing_path(&root.join("a.md"), panes_size(), true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(cursor(&mut view), A_MD);
    let mut twin = viewing_path(&root.join("a.md"), panes_size(), true);
    ok(&mut twin, "pane.toggle", json!({"name": "dir"}));
    key(&mut twin, "j");

    wheel(&mut view, true, 10, 6);

    assert_eq!(cursor(&mut view), B_MD);
    assert_eq!(focus(&mut view), "dir");
    assert_eq!(state(&mut view), state(&mut twin));
}

// ----- modal state: a click or a tick does nothing while something is open

/// The same click that follows the link when nothing is open.
fn link_click(view: &mut EventLoop) {
    let (col, row) = cell_of(view, "link text", 1);
    click(view, col, row);
}

#[test]
fn the_click_that_follows_a_link_does_nothing_while_the_search_prompt_is_open() {
    // Decision: a click does not follow or move the cursor while the
    // prompt is open.
    let (_tmp, path) = doc_path();
    let mut free = viewer(&path);
    link_click(&mut free);
    assert_eq!(
        current(&mut free),
        "other.md",
        "with nothing open it follows"
    );

    let mut view = viewer(&path);
    key(&mut view, "/");
    let open = state(&mut view);
    link_click(&mut view);
    assert_eq!(state(&mut view), open);
}

#[test]
fn the_click_that_follows_a_link_does_nothing_while_the_hints_are_showing() {
    // Decision: the hints are a modal state of their own; a click
    // neither follows nor places the cursor.
    let (_tmp, path) = doc_path();
    let mut free = viewer(&path);
    link_click(&mut free);
    assert_eq!(current(&mut free), "other.md");

    let mut view = viewer(&path);
    // The hint label is drawn over the link's first cell, so find the
    // link before the hints show.
    let (link_col, link_row) = cell_of(&mut view, "link text", 1);
    key(&mut view, "f");
    let open = state(&mut view);
    let (col, row) = cell_of(&mut view, "plain", 1);
    click(&mut view, col, row);
    assert_eq!(state(&mut view), open, "no cursor move");
    click(&mut view, link_col, link_row);
    assert_eq!(state(&mut view), open, "no follow");
}

#[test]
fn a_click_while_a_selection_is_active_clears_it_and_does_nothing_else() {
    // Decision of the mouse-selection story: a press and release on one
    // cell clears the selection; it follows no link and moves no cursor.
    let (_tmp, path) = doc_path();
    let mut free = viewer(&path);
    link_click(&mut free);
    assert_eq!(current(&mut free), "other.md");

    let mut view = viewer(&path);
    focus_lost(&mut view);
    // A selection outside the cursor mode, as a drag makes it:
    // `sel.start` would enter the mode (P48).
    let range = json!({"start": {"offset": 0}, "end": {"offset": 3}});
    ok(&mut view, "sel.set", json!({ "range": range }));
    ok(&mut view, "sel.get", json!({}));
    let open = state(&mut view);
    link_click(&mut view);
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "no selection is active: {error}");
    let after = state(&mut view);
    for part in ["doc", "history", "panes"] {
        assert_eq!(after[part], open[part], "{part}");
    }
    assert_eq!(after["view"]["cursor"], open["view"]["cursor"]);
    assert_eq!(current(&mut view), "doc.md");
}

#[test]
fn the_wheel_scrolls_when_nothing_is_open_and_does_nothing_while_the_prompt_is() {
    let (_tmp, path) = long_text();
    let mut free = viewing_path(&path, size(), true);
    wheel(&mut free, true, 5, 5);
    assert_ne!(cursor(&mut free), 1, "with nothing open it scrolls");

    let mut view = viewing_path(&path, size(), true);
    key(&mut view, "/");
    let open = state(&mut view);
    wheel(&mut view, true, 5, 5);
    assert_eq!(state(&mut view), open);
}

// ----- a mouse that is released

#[test]
fn with_the_mouse_released_a_click_does_nothing_and_with_it_back_it_follows() {
    let (_tmp, path) = doc_path();
    let mut view = viewer(&path);
    view.front_end_mut().set_virtual_mouse(false);
    ok(&mut view, "view.info", json!({}));
    assert!(
        status(&mut view).contains("mouse off"),
        "{:?}",
        status(&mut view)
    );
    let released = state(&mut view);
    link_click(&mut view);
    wheel(&mut view, true, 5, 5);
    assert_eq!(state(&mut view), released);

    view.front_end_mut().set_virtual_mouse(true);
    ok(&mut view, "view.info", json!({}));
    link_click(&mut view);
    assert_eq!(current(&mut view), "other.md");
}

#[test]
fn on_a_terminal_that_cannot_report_a_mouse_a_stray_click_does_nothing() {
    let (_tmp, path) = doc_path();
    let mut view = viewing_path(&path, size(), false);
    let before = state(&mut view);
    link_click(&mut view);
    assert_eq!(state(&mut view), before);
    assert!(status(&mut view).contains("no mouse"));
    // The same click, with a mouse: follows (the viewer is otherwise equal).
    let (_tmp, path) = doc_path();
    let mut with = viewer(&path);
    link_click(&mut with);
    assert_eq!(current(&mut with), "other.md");
}
