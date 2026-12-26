//! Going to the bottom of a last line of 16 MiB stays within the bound
//! (release 2, goto-bottom-long-last-line): `view.goto target=bottom` on
//! a file whose last line is 16 MiB takes less than the bound of
//! `long_line_budget.rs`, and leaves the cursor on the screen. The bound
//! is the one of that file, for the same reasons. The file is made in a
//! temporary directory, not kept in the repository.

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

fn two_lines(ended: bool) -> String {
    let pattern = "the quick brown fox jumps over the lazy dog, 0123456789; ";
    let mut text = String::from("first\n");
    text.push_str(&pattern.repeat(LINE / pattern.len() + 1));
    if ended {
        text.push('\n');
    }
    text
}

fn goes_to_the_bottom_within_the_budget(text: &str, what: &str) {
    let (_dir, path) = file("big.txt", text);
    // Each round from a new viewer, so that each goes the whole way.
    let mut last = None;
    let round = || {
        let mut view = viewing_path(&path, SIZE, false);
        let (_, took) = thread_time(|| ok(&mut view, "view.goto", json!({"target": "bottom"})));
        println!("view.goto bottom, {what}: {} ms, {BUILD}", took.as_millis());
        last = Some(view);
        [took]
    };
    in_turns(1, round, |&[took]| took < BUDGET)
        .unwrap_or_else(|[took]| panic!("{took:?} for view.goto bottom, {what}, {BUILD}"));
    let mut view = last.expect("one round at least");
    let at = ok(&mut view, "view.cursor", json!({}));
    let from = top(&mut view);
    let row = at["index"].as_u64().unwrap();
    assert_eq!(at["line"], json!(2), "the cursor is on the last line: {at}");
    assert!(
        from <= row && row < from + 28,
        "the cursor row {row} is on the screen from {from}: {at}"
    );
}

#[test]
fn bottom_of_a_last_line_of_16_mib_stays_within_the_budget_and_on_the_screen() {
    goes_to_the_bottom_within_the_budget(&two_lines(true), "final line break");
}

#[test]
fn bottom_of_an_unended_last_line_of_16_mib_stays_within_the_budget_and_on_the_screen() {
    goes_to_the_bottom_within_the_budget(&two_lines(false), "no final line break");
}
