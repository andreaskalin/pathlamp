//! A click in the directory pane whose listing has changed on the disk since
//! the pane listed it, with `view.wrap` on: the entry clicked is selected and
//! stays on the row clicked, whatever came or went above it, and however many
//! rows the names take.
//!
//! The pane draws 20 characters of a name in a row.

mod mouse_common;
#[allow(dead_code)]
mod pane_click_listing_common;

use std::path::Path;

use pane_click_listing_common::*;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::json;
use tempfile::TempDir;

/// The characters of a name in one row of the pane.
const WIDTH: usize = 20;

/// A name that begins with `stem`, sorts after it and before the next file,
/// and no two rows of which read alike: two rows with `units` 4, three with 8.
fn long(stem: &str, units: usize) -> String {
    let units = ('a'..='z').take(units);
    units.fold(stem.to_owned(), |name, unit| format!("{name}-{stem}{unit}"))
}

/// The files `f00` to `f29`, and long names among them.
fn wrapped() -> TempDir {
    let dir = listed();
    for name in [long("f03", 4), long("f13", 4), long("f16", 8)] {
        add(dir.path(), &name);
    }
    dir
}

fn add(dir: &Path, name: &str) {
    std::fs::write(dir.join(name), "x\n").unwrap();
}

/// The names in the directory, as the pane lists them.
fn names(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).unwrap();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The rows `name` takes in the wrapping pane.
fn rows_of(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    chars
        .chunks(WIDTH)
        .map(|row| row.iter().collect())
        .collect()
}

/// A viewer on a file of `dir`, and beside it the pane without the focus, its
/// first row reading `first`: a name, or the second row of `f13`'s long one.
fn beside(dir: &TempDir, margin: usize, wrap: bool, first: &str) -> EventLoop {
    // Scrolled there with no margin, which would move the top past some rows.
    let mut view = beside_file(dir, 0, 0, 4);
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    if wrap {
        ok(&mut view, "view.wrap", json!({}));
    }
    ok(&mut view, "view.goto", json!({"target": "top"}));
    ok(&mut view, "view.cursor", json!({"index": 0}));
    // A step goes by whole entries: a later row of a name comes to the top
    // when the cursor goes to an entry just under the pane.
    let later = rows_of(&long("f13", 4))[1].clone();
    let step_to = if first == later { "f13" } else { first };
    for _ in 0..60 {
        if listing(&mut view)[0] == step_to {
            break;
        }
        ok(&mut view, "view.scroll", json!({"unit": "line"}));
    }
    if first == later {
        // `index` counts rows: the pane's nine, and two more.
        let under = top(&mut view) + u64::from(ROWS) + 1;
        ok(&mut view, "view.cursor", json!({ "index": under }));
    }
    assert_eq!(listing(&mut view)[0], first, "set-up: the pane's first row");
    view.view_mut().set_margin(margin);
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    view
}

/// What comes and goes on the disk while the pane is not looking.
struct Change {
    what: &'static str,
    added: Vec<String>,
    removed: Vec<String>,
}

fn change(what: &'static str, added: &[String], removed: &[String]) -> Change {
    Change {
        what,
        added: added.to_vec(),
        removed: removed.to_vec(),
    }
}

/// Makes `change` behind the back of a pane whose first row reads `first`,
/// clicks its `row`th row twice and says what went wrong: both times the entry
/// clicked must be selected and the row clicked read as it did; the document
/// does not move. `None` if the entry clicked is one the change removes.
fn clicked(
    change: &Change,
    margin: usize,
    wrap: bool,
    first: &str,
    row: u16,
) -> Option<Result<(), String>> {
    let dir = wrapped();
    let mut view = beside(&dir, margin, wrap, first);
    let before = listing(&mut view);
    let read = before[usize::from(row)].clone();
    let entry = names(dir.path()).into_iter().find(|name| {
        if wrap {
            rows_of(name).contains(&read)
        } else {
            // A long name is cut in the middle.
            let cut = read.split_once('…');
            *name == read || cut.is_some_and(|(a, b)| name.starts_with(a) && name.ends_with(b))
        }
    });
    let entry = entry.unwrap_or_else(|| panic!("set-up: no entry reads {read:?}"));
    if change.removed.contains(&entry) {
        return None;
    }
    let shown = document(&mut view);
    for name in &change.added {
        add(dir.path(), name);
    }
    for name in &change.removed {
        std::fs::remove_file(dir.path().join(name)).unwrap();
    }
    assert_eq!(listing(&mut view), before, "set-up: not seen yet");

    let mut twice = || {
        for nth in ["first", "second"] {
            click(&mut view, COL, FIRST + row);
            let at = usize::try_from(cursor(&mut view)).unwrap() - 1;
            let on = names(dir.path())[at].clone();
            if on != entry {
                return Err(format!("{nth} click: on {on}, not {entry}"));
            }
            let now = listing(&mut view)[usize::from(row)].clone();
            if now != read {
                return Err(format!("{nth} click: the row reads {now:?}, not {read:?}"));
            }
            if document(&mut view) != shown {
                return Err(format!("{nth} click: the document shows another text"));
            }
        }
        ok(&mut view, "pane.focus", json!({"name": "document"}));
        let at = (top(&mut view), cursor(&mut view));
        if at != (20, 25) {
            return Err(format!("the document is at {at:?}"));
        }
        Ok(())
    };
    Some(twice())
}

/// Clicks every row of a pane whose first row reads `first`, after each of
/// `changes`.
fn every_row(changes: &[Change], wrap: bool, first: &str) {
    let mut failures = Vec::new();
    // Without wrapping one margin says enough.
    let margins: &[usize] = if wrap { &[0, 2] } else { &[2] };
    for change in changes {
        for &margin in margins {
            for row in 0..ROWS {
                if let Some(Err(why)) = clicked(change, margin, wrap, first, row) {
                    let what = change.what;
                    failures.push(format!("{what}, margin {margin}, row {row}, {why}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Above a pane that begins at `f13`: names of one row, which are right
/// already, apart from those of several.
fn above_of_one_row() -> Vec<Change> {
    vec![
        change("one row added above", &["a0".into()], &[]),
        change("one row removed above", &[], &[name(2)]),
    ]
}

fn above_of_several_rows() -> Vec<Change> {
    vec![
        change("three rows added above", &[long("a0", 8)], &[]),
        change("two rows removed above", &[], &[long("f03", 4)]),
    ]
}

/// Between the first row of a pane that begins at `f13` and the entry clicked;
/// for the rows above the change, below it.
fn between_of_one_row() -> Vec<Change> {
    vec![
        change("one row added between", &["f13z".into()], &[]),
        change("one row removed between", &[], &[name(14)]),
        change("the one row at the top removed", &[], &[name(13)]),
    ]
}

fn between_of_several_rows() -> Vec<Change> {
    vec![
        change("three rows added between", &[long("f13z", 8)], &[]),
        change("two rows removed between", &[], &[long("f13", 4)]),
    ]
}

fn below() -> Vec<Change> {
    vec![
        change("one row added below", &["f17z".into()], &[]),
        change("three rows added below", &[long("f17z", 8)], &[]),
        change("one row removed below", &[], &[name(18)]),
        change("three rows removed below", &[], &[long("f16", 8)]),
    ]
}

fn several() -> Vec<Change> {
    vec![
        change(
            "several added",
            &["a0".into(), long("a1", 8), long("f13z", 4), "f17z".into()],
            &[],
        ),
        change(
            "several removed",
            &[],
            &[name(1), long("f03", 4), long("f13", 4), name(18)],
        ),
        change(
            "several added and removed",
            &[long("a0", 4), "f13z".into()],
            &[name(2), long("f13", 4)],
        ),
        // As many names as go, so that the entries after them keep their
        // lines and only the rows move.
        change(
            "a long name for a short one above",
            &[long("a0", 8)],
            &[name(2)],
        ),
        change(
            "a short name for a long one above",
            &["a0".into()],
            &[long("f03", 4)],
        ),
    ]
}

#[test]
fn an_entry_of_one_row_that_comes_or_goes_above_the_pane_leaves_the_entry_clicked() {
    every_row(&above_of_one_row(), true, "f13");
}

#[test]
fn an_entry_of_several_rows_that_comes_or_goes_above_the_pane_leaves_the_entry_clicked() {
    every_row(&above_of_several_rows(), true, "f13");
}

#[test]
fn an_entry_of_one_row_that_comes_or_goes_above_the_entry_clicked_leaves_it() {
    every_row(&between_of_one_row(), true, "f13");
}

#[test]
fn an_entry_of_several_rows_that_comes_or_goes_above_the_entry_clicked_leaves_it() {
    every_row(&between_of_several_rows(), true, "f13");
}

#[test]
fn an_entry_that_comes_or_goes_below_the_entry_clicked_leaves_it() {
    every_row(&below(), true, "f13");
}

#[test]
fn entries_that_come_and_go_at_once_leave_the_entry_clicked() {
    every_row(&several(), true, "f13");
}

#[test]
fn a_pane_that_begins_on_a_later_row_of_a_name_keeps_the_entry_clicked() {
    let first = rows_of(&long("f13", 4))[1].clone();
    let mut changes = above_of_one_row();
    changes.extend(above_of_several_rows());
    changes.push(change("one row added between", &["f13z".into()], &[]));
    changes.push(change("three rows added between", &[long("f13z", 8)], &[]));
    changes.push(change("one row removed between", &[], &[name(14)]));
    changes.push(change(
        "the name the pane begins in removed",
        &[],
        &[long("f13", 4)],
    ));
    every_row(&changes, true, &first);
}

#[test]
fn without_wrap_the_entry_clicked_stays_as_before() {
    let mut changes = above_of_one_row();
    changes.extend(above_of_several_rows());
    changes.extend(between_of_one_row());
    changes.extend(between_of_several_rows());
    changes.extend(below());
    changes.extend(several());
    every_row(&changes, false, "f13");
}

/// The entry `clicked` is selected and in sight.
fn in_sight(view: &mut EventLoop, dir: &Path, clicked: &str) {
    assert_eq!(focus(view), "dir");
    let at = usize::try_from(cursor(view)).unwrap() - 1;
    assert_eq!(names(dir)[at], clicked);
    let rows = listing(view);
    assert!(rows.contains(&rows_of(clicked)[0]), "{clicked}: {rows:?}");
}

#[test]
fn an_entry_that_the_start_of_the_listing_does_not_let_stay_is_selected_and_in_sight() {
    // Fewer rows are left above the entry than were above the row clicked.
    for (row, entry) in [(6, long("f16", 8)), (8, long("f16", 8)), (4, name(15))] {
        let dir = wrapped();
        let mut view = beside(&dir, 0, true, "f13");
        for gone in names(dir.path())
            .into_iter()
            .take_while(|name| *name < entry)
        {
            if gone != name(15) {
                std::fs::remove_file(dir.path().join(gone)).unwrap();
            }
        }

        click(&mut view, COL, FIRST + row);

        in_sight(&mut view, dir.path(), &entry);
    }
}

#[test]
fn an_entry_that_the_end_of_the_listing_does_not_let_stay_is_selected_and_in_sight() {
    let last = long("f29", 8);
    for row in 6..ROWS {
        let dir = wrapped();
        add(dir.path(), &last);
        // The last entry's three rows are the pane's last.
        let mut view = beside(&dir, 0, true, "f24");
        assert_eq!(listing(&mut view)[6..], rows_of(&last), "set-up");
        // Much comes above and everything after `f24` goes, but the last.
        add(dir.path(), &long("a0", 8));
        for index in 0..FILES {
            if index != 15 && index != 24 {
                std::fs::remove_file(dir.path().join(name(index))).unwrap();
            }
        }

        click(&mut view, COL, FIRST + row);

        in_sight(&mut view, dir.path(), &last);
    }
}

#[test]
fn an_entry_cut_off_at_the_panes_lower_edge_stays_there_when_clicked() {
    // Two of the three rows of `f16`'s long name are the pane's last.
    let dir = wrapped();
    let cut = listing(&mut beside(&dir, 0, true, "f12"));
    assert_eq!(cut[7..], rows_of(&long("f16", 8))[..2], "set-up");

    let mut changes = vec![change("nothing changed", &[], &[])];
    changes.extend(above_of_one_row());
    changes.extend(above_of_several_rows());
    changes.extend(between_of_one_row());
    changes.extend(between_of_several_rows());
    every_row(&changes, true, "f12");
}
