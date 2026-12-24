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
use typed_place_common::{Screen, resize, screen};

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

/// With the cursor mode off the cursor's row is the match's, or after a
/// lower screen another one: that text stays on its row.
#[test]
fn the_same_with_the_mode_off_while_a_search_is_typed() {
    for sizes in [&[][..], &[(30, 9)], &[(30, 9), (30, 12)]] {
        // Rows more or less than the screen has left below the match.
        for (old, new) in [
            (json(1), json(1).replacen('[', "[1,2,", 1)),
            (json(1).replacen('[', "[1,2,", 1), json(1)),
            (json(5), json(1)),
        ] {
            let (_tmp, path) = file("a.json", &old);
            let mut view = selecting_path(&path, 30, 12);
            key(&mut view, "/");
            type_keys(&mut view, "\"id\":40");
            for &size in sizes {
                resize(&mut view, size);
            }
            let before = screen(&mut view);
            reload(&mut view, &new);
            assert_eq!(screen(&mut view).rows, before.rows, "{sizes:?}");
        }
    }
}

/// A search without a match leaves the cursor where it was, also on a row
/// that draws no character.
#[test]
fn a_blank_row_stays_with_the_mode_off_while_a_search_is_typed() {
    let text = "## Head\n\nsome words\n\n".repeat(20);
    for down in 0..12 {
        let (_tmp, path) = file("a.md", &text);
        let mut view = selecting_path(&path, 30, 12);
        for _ in 0..down {
            key(&mut view, "j");
        }
        key(&mut view, "/");
        type_keys(&mut view, "nothere");
        let before = screen(&mut view);
        reload(&mut view, &text);
        assert_eq!(screen(&mut view), before, "{down} down");
    }
}
