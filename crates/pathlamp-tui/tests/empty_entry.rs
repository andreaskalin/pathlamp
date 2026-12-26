//! An entry of a list is its whole row, also when the line it shows is
//! empty: the first text column of such a row is the entry's link, to
//! follow, to step to, to click, to take a hint and to copy.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

use empty_entry_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Three empty lines: a list with no text in any entry.
const ALL_EMPTY: &str = "\n\n\n";

/// Empty entries (1, 3 and 5) before, between and after two entries of
/// three rows each at [`WIDTH`].
fn long_and_empty(wrap: bool) -> (EventLoop, tempfile::TempDir) {
    let long = "a".repeat(90);
    let text = format!("\n{long}\n\n{long}\n\n");
    let (mut view, dir) = filtered(&text, FILTER, WIDTH, HEIGHT);
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": wrap }),
    );
    view.draw().unwrap();
    (view, dir)
}

// ----- enter, tab, shift-tab and copying the target

#[test]
fn enter_on_an_empty_row_opens_the_file_at_that_line() {
    for entry in EMPTY {
        let (mut view, _dir) = list();
        go(&mut view, entry);
        key(&mut view, "enter");
        assert_eq!(at(&mut view), in_file(LINES[entry - 1]), "entry {entry}");
    }
}

#[test]
fn tab_and_shift_tab_stop_at_every_entry_in_order() {
    let (mut view, _dir) = list();
    for (entry, line) in (1..).zip(LINES) {
        key(&mut view, "tab");
        assert_eq!(cursor(&mut view), entry);
        assert_eq!(yanked_line(&mut view), Some(line), "entry {entry}");
    }
    let back: Vec<_> = (1..).zip(LINES).take(5).collect();
    for (entry, line) in back.into_iter().rev() {
        key(&mut view, "shift-tab");
        assert_eq!(cursor(&mut view), entry);
        assert_eq!(yanked_line(&mut view), Some(line), "entry {entry}");
    }
}

#[test]
fn shift_tab_without_a_focus_goes_to_an_empty_last_entry() {
    let (mut view, _dir) = list();
    key(&mut view, "shift-tab");
    assert_eq!(cursor(&mut view), 6);
    key(&mut view, "enter");
    assert_eq!(at(&mut view), in_file(8));
}

#[test]
fn a_list_of_only_empty_entries_is_stepped_through_and_followed() {
    for entry in 1..=3_u64 {
        let (mut view, _dir) = filtered(ALL_EMPTY, "^$", WIDTH, HEIGHT);
        for _ in 0..entry {
            step(&mut view, "next");
        }
        assert_eq!(cursor(&mut view), entry);
        let followed = dispatch(&mut view, "view.follow", json!({}));
        assert!(followed.is_ok(), "entry {entry}: {followed:?}");
        assert_eq!(at(&mut view), in_file(entry), "entry {entry}");
    }
}

#[test]
fn the_target_of_a_focused_empty_entry_is_the_file_and_the_line() {
    let (mut view, dir) = list();
    let file = std::fs::canonicalize(dir.path().join("lines.txt")).unwrap();
    for _ in 0..3 {
        step(&mut view, "next");
    }
    ok(&mut view, "sel.yank", json!({ "target": "link" }));
    assert_eq!(copied(), [format!("{}:4", file.display())]);
}

/// Entry 3, between two long ones, wrapped or not, and with the
/// unwrapped list scrolled sideways.
#[test]
fn an_empty_entry_among_long_ones_is_stepped_to_and_followed() {
    for (wrap, sideways) in [(true, 0), (false, 0), (false, 20)] {
        let (mut view, _dir) = long_and_empty(wrap);
        if sideways > 0 {
            ok(&mut view, "view.hscroll", json!({ "offset": sideways }));
        }
        for entry in 1..=5 {
            step(&mut view, "next");
            assert_eq!(cursor(&mut view), entry, "wrap {wrap}, {sideways} sideways");
        }
        step(&mut view, "prev");
        step(&mut view, "prev");
        ok(&mut view, "view.follow", json!({}));
        assert_eq!(at(&mut view), in_file(3), "wrap {wrap}, {sideways}");
    }
}
