//! A reload that adds or takes rows before the cursor in its own source
//! line, as in one-line JSON, keeps the cursor's character on its row of
//! the screen (typed-place-after-resize, release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use column_motions_common::*;
use mouse_common::{file, key};
use mouse_select_common::selecting_path;
use reload_while_typing_common::{reload, type_keys};
use typed_place_common::{Screen, screen};

/// Records `first` to 60 on one line.
fn json(first: usize) -> String {
    let record = |n: usize| format!("{{\"id\":{n},\"text\":\"{}\"}}", "some words ".repeat(6));
    let records: Vec<String> = (first..=60).map(record).collect();
    format!("[{}]\n", records.join(","))
}

/// The cursor on the 40th record, `typed` in the search prompt if any, and
/// the records from `to` instead of `from`: the same screen.
fn stays(from: usize, to: usize, typed: Option<&str>) {
    let (old, new) = (json(from), json(to));
    let (_tmp, path) = file("a.json", &old);
    let mut view = selecting_path(&path, 30, 12);
    column_on(&mut view);
    let at = |text: &str| text.find("\"id\":40,").unwrap() + 1;
    place(&mut view, 1, at(&old));
    if let Some(typed) = typed {
        key(&mut view, "/");
        type_keys(&mut view, typed);
    }
    let before = screen(&mut view);
    reload(&mut view, &new);
    let after = screen(&mut view);
    // The search may have scrolled the cursor's row away.
    let from_end = |text: &str, seen: &Screen| text.len() - num(&seen.at, "col");
    let was = from_end(&old, &before);
    assert_eq!(from_end(&new, &after), was, "the character");
    assert_eq!(after.rows, before.rows, "the screen");
}

#[test]
fn records_added_before_the_cursor_leave_the_screen() {
    stays(5, 1, None);
}

#[test]
fn records_removed_before_the_cursor_leave_the_screen() {
    stays(1, 5, None);
}

#[test]
fn records_added_or_removed_while_a_search_is_typed_leave_the_screen() {
    stays(5, 1, Some("words"));
    stays(1, 5, Some("words"));
}
