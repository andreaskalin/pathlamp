//! A reload with the cursor on a last line of 16 MiB does not stall the
//! viewer (release 2, reload-place-regressions): `doc.reload` of a file
//! whose second and last line is 16 MiB, shown as written (a text
//! file), the cursor on that line, stays within the bound. The line is
//! ASCII in one test and made of text that is not ASCII in the other,
//! each with and without a final line break.
//!
//! The place held over a reload asks where the line after the cursor's
//! line starts; with none there, the window grew until it held every
//! piece of the line: 1.45 s in a release build and 8.5 s in a debug
//! build for 16 MiB, at every save of the file (the measures are
//! `reload-place-regressions`' own refinement, before the fix).
//!
//! The bound is the one of `long_line_budget.rs` and for the same
//! reasons: it leaves room for a CI runner, up to 4.6 times slower than
//! the development machine in a debug build, and still fails on that
//! cost in both builds. The files are made in a temporary directory,
//! not kept in the repository.

mod mouse_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use std::time::Duration;
use thread_time::thread_time;

use mouse_common::*;
use pathlamp_tui::Size;
use serde_json::json;

/// The bound on one turn, in a debug build and in a release build: the
/// one of `long_line_budget.rs`.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(4000)
} else {
    Duration::from_millis(400)
};

const SIZE: Size = Size {
    width: 100,
    height: 30,
};

const BUILD: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

/// The length of the last line, in bytes.
const LINE: usize = 16 * 1024 * 1024;

/// A short first line and a last line of `LINE` bytes or a little more,
/// `pattern` repeated; with a line break at its end if `ended`.
fn two_lines(pattern: &str, ended: bool) -> String {
    let mut text = String::from("first\n");
    text.push_str(&pattern.repeat(LINE / pattern.len() + 1));
    if ended {
        text.push('\n');
    }
    text
}

/// Opens `text` as a text file, puts the cursor on its last line, and
/// reloads it, within the budget.
fn reload_with_the_cursor_on_the_last_line(text: &str, what: &str) {
    let (_dir, path) = file("big.txt", text);
    // Each round from a new viewer.
    let mut last = None;
    let round = || {
        let mut view = viewing_path(&path, SIZE, false);
        ok(
            &mut view,
            "view.goto",
            json!({"target": "line", "value": 2}),
        );
        let at = ok(&mut view, "view.cursor", json!({}));
        assert_eq!(at["line"], json!(2), "the cursor is on the last line: {at}");
        let params = json!({"path": path.to_str().unwrap()});
        let (_, took) = thread_time(|| ok(&mut view, "doc.reload", params));
        println!("doc.reload, {what}: {} ms, {BUILD}", took.as_millis());
        last = Some(view);
        [took]
    };
    in_turns(1, round, |&[took]| took < BUDGET)
        .unwrap_or_else(|[took]| panic!("{took:?} for doc.reload, {what}, {BUILD}"));
    let mut view = last.expect("one round at least");
    let at = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(at["line"], json!(2), "the cursor stays: {at}");
}

fn ascii(ended: bool) -> String {
    two_lines(
        "the quick brown fox jumps over the lazy dog, 0123456789; ",
        ended,
    )
}

/// A wide character and a combining mark in every 64 bytes, so in every
/// piece.
fn not_ascii(ended: bool) -> String {
    two_lines(
        "na\u{ef}ve caf\u{e9} \u{6f22}\u{5b57} e\u{301} the lazy dog jumps 0123456789 ",
        ended,
    )
}

#[test]
fn a_reload_with_the_cursor_on_a_last_line_of_16_mib_of_ascii_stays_within_the_budget() {
    reload_with_the_cursor_on_the_last_line(&ascii(true), "ascii, final line break");
}

#[test]
fn a_reload_with_the_cursor_on_an_unended_last_line_of_16_mib_of_ascii_stays_within_the_budget() {
    reload_with_the_cursor_on_the_last_line(&ascii(false), "ascii, no final line break");
}

#[test]
fn a_reload_with_the_cursor_on_a_last_line_of_16_mib_that_is_not_ascii_stays_within_the_budget() {
    reload_with_the_cursor_on_the_last_line(&not_ascii(true), "not ascii, final line break");
}

#[test]
fn a_reload_with_the_cursor_on_an_unended_last_line_of_16_mib_that_is_not_ascii_stays_within_the_budget()
 {
    reload_with_the_cursor_on_the_last_line(&not_ascii(false), "not ascii, no final line break");
}
