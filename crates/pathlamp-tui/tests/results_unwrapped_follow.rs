//! A results document that is not wrapped, also scrolled sideways: a
//! step of the cursor is an entry (P105), and an entry is followed,
//! stepped to, clicked and hinted as when it wraps.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;
mod results_unwrapped_common;

use pathlamp_tui::EventLoop;
use results_unwrapped_common::*;
use serde_json::json;

/// Unscrolled, and scrolled so that the long entries start left of the
/// screen.
const OFFSETS: [usize; 2] = [0, 20];

/// The entry that is empty; its one cell is its whole link.
const EMPTY_ENTRY: u64 = 2;

/// The entry and the layout row the cursor is on.
fn at_row(view: &mut EventLoop) -> (u64, u64) {
    let index = ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    (cursor(view), index)
}

fn in_project(view: &mut EventLoop, entry: usize) {
    let (name, line) = TREE_TARGETS[entry - 1];
    assert_eq!(at(view), (name.to_owned(), line), "entry {entry}");
}

fn unwrapped_tree(offset: usize) -> (EventLoop, tempfile::TempDir) {
    let (mut view, dir) = tree_listed();
    cut(&mut view);
    scroll_to(&mut view, offset);
    assert_eq!(body(&mut view), shown(&tree_entries(), offset), "premise");
    (view, dir)
}

// ----- the cursor

#[test]
fn j_and_k_step_an_entry_and_a_row() {
    for offset in OFFSETS {
        let (mut view, _dir) = unwrapped(offset);
        for entry in 2..=5 {
            key(&mut view, "j");
            assert_eq!(at_row(&mut view), (entry, entry - 1), "j at {offset}");
        }
        for entry in (1..=4).rev() {
            key(&mut view, "k");
            assert_eq!(at_row(&mut view), (entry, entry - 1), "k at {offset}");
        }
    }
}

#[test]
fn enter_and_view_follow_open_the_entry_at_the_cursor() {
    for offset in OFFSETS {
        for (entry, line) in (1..).zip(FILE_LINES) {
            let (mut view, _dir) = unwrapped(offset);
            go(&mut view, entry);
            key(&mut view, "enter");
            assert_eq!(at(&mut view), in_file(line), "enter on {entry} at {offset}");

            let (mut view, _dir) = unwrapped(offset);
            go(&mut view, entry);
            ok(&mut view, "view.follow", json!({}));
            assert_eq!(at(&mut view), in_file(line), "follow {entry} at {offset}");
        }
    }
}

#[test]
fn enter_opens_the_entry_of_a_project_search() {
    for offset in OFFSETS {
        for entry in 1..=TREE_TARGETS.len() {
            let (mut view, _dir) = unwrapped_tree(offset);
            go(&mut view, entry);
            key(&mut view, "enter");
            in_project(&mut view, entry);
        }
    }
}

// ----- the link focus

#[test]
fn tab_stops_at_every_entry_and_the_focus_is_drawn_on_its_row() {
    // The cells of each entry's row that are on the screen.
    let cells = [6, 1, WIDTH, 14, WIDTH];
    for offset in OFFSETS {
        let (mut view, _dir) = unwrapped(offset);
        for (entry, line) in (1..).zip(FILE_LINES) {
            key(&mut view, "tab");
            assert_eq!(cursor(&mut view), u64::try_from(entry).unwrap());
            assert_eq!(yanked_line(&mut view), Some(line), "{entry} at {offset}");
            // The empty entry's cell is not asked for when scrolled.
            if offset > 0 && u64::try_from(entry).unwrap() == EMPTY_ENTRY {
                continue;
            }
            for other in 1..=FILE_LINES.len() {
                let expected: Vec<u16> = if other == entry {
                    (1..=cells[entry - 1]).collect()
                } else {
                    Vec::new()
                };
                assert_eq!(
                    reversed_on(&mut view, row_of(other), WIDTH),
                    expected,
                    "row of {other}, focus on {entry}, at {offset}"
                );
            }
        }
    }
}

#[test]
fn tab_steps_through_the_rows_of_a_project_search() {
    for offset in OFFSETS {
        let (mut view, _dir) = unwrapped_tree(offset);
        for entry in 1..=TREE_TARGETS.len() {
            key(&mut view, "tab");
            assert_eq!(cursor(&mut view), u64::try_from(entry).unwrap());
            for other in 1..=TREE_TARGETS.len() {
                assert_eq!(
                    !reversed_on(&mut view, row_of(other), WIDTH).is_empty(),
                    other == entry,
                    "row of {other}, focus on {entry}, at {offset}"
                );
            }
        }
        key(&mut view, "enter");
        in_project(&mut view, TREE_TARGETS.len());
    }
}

// ----- a click

#[test]
fn a_click_on_a_cell_of_an_entry_follows_it() {
    for offset in OFFSETS {
        // A column of each entry's text, to its right end for the long.
        let cols = [5, 1, 40, 10, 30];
        for (entry, line) in (1..).zip(FILE_LINES) {
            if offset > 0 && u64::try_from(entry).unwrap() == EMPTY_ENTRY {
                continue;
            }
            let (mut view, _dir) = unwrapped(offset);
            click(&mut view, cols[entry - 1], row_of(entry));
            assert_eq!(at(&mut view), in_file(line), "{entry} at {offset}");
        }
    }
}

#[test]
fn a_click_on_a_match_of_a_project_search_follows_it() {
    for offset in OFFSETS {
        for entry in [3, 5, 7] {
            let (mut view, _dir) = unwrapped_tree(offset);
            click(&mut view, 30, row_of(entry));
            in_project(&mut view, entry);
        }
    }
}

// ----- hints

/// The labels `hints.show` gave, and the line each leads to.
fn hinted(view: &mut EventLoop) -> Vec<(String, u64)> {
    ok(view, "hints.show", json!({}))["labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|label| {
            let target = label["target"].as_str().unwrap();
            (
                label["label"].as_str().unwrap().to_owned(),
                target.rsplit_once(':').unwrap().1.parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn the_entries_are_given_hints_on_their_rows_and_followed_by_them() {
    for offset in OFFSETS {
        for (entry, line) in (1..).zip(FILE_LINES) {
            if offset > 0 && u64::try_from(entry).unwrap() == EMPTY_ENTRY {
                continue;
            }
            let (mut view, _dir) = unwrapped(offset);
            let hints = hinted(&mut view);
            let hint = hints.iter().find(|hint| hint.1 == line);
            let label = hint.map(|hint| hint.0.clone());
            let label = label.unwrap_or_else(|| panic!("no hint for {entry}: {hints:?}"));
            let row = body(&mut view)[entry - 1].clone();
            assert!(row.starts_with(&label), "{label} on {row:?} at {offset}");
            key(&mut view, &label);
            assert_eq!(at(&mut view), in_file(line), "{entry} at {offset}");
        }
    }
}

#[test]
fn the_rows_of_a_project_search_are_followed_by_hint() {
    for offset in OFFSETS {
        let (mut view, _dir) = unwrapped_tree(offset);
        let labels = ok(&mut view, "hints.show", json!({}))["labels"].clone();
        let labels = labels.as_array().unwrap().clone();
        assert_eq!(labels.len(), TREE_TARGETS.len(), "at {offset}");
        // The match of the long line 3.
        key(&mut view, labels[2]["label"].as_str().unwrap());
        in_project(&mut view, 3);
    }
}
