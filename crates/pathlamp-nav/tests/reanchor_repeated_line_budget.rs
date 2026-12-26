//! Re-anchoring in a 16 MiB text of equal lines stays within a bound
//! (release 2, reanchor-repeated-line): a place on a repeated line is
//! told from its twins by the lines around it, and when every line is
//! the same that is millions of candidates that all agree. The cost must
//! stay linear in the text: no comparing of candidates with each other,
//! no scan of the text for each candidate.
//!
//! The bound is the one of the other 16 MiB budgets (`long_line_budget.rs`
//! in pathlamp-tui): it leaves room for a CI runner, up to 4.6 times
//! slower than the development machine in a debug build.
//!
//! The text is one line of `#` inserted at the top of 16 MiB of `}` lines
//! (2 bytes each), or of blank lines, and one line ten lines below the
//! place changed to `#`, so that the bytes around the place are no longer
//! the same and the exact stage does not answer. The place is on a line in
//! the middle. Every line is a twin of every other and has the same
//! neighbours, so they do not tell the lines apart and the one nearest the
//! old place shifted by what was inserted above is taken: the next line.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use std::time::Duration;
use thread_time::thread_time;

use pathlamp_nav::re_anchor;
use pathlamp_text::TextStore;

const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(4000)
} else {
    Duration::from_millis(400)
};

const BUILD: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

const SIZE: usize = 16 * 1024 * 1024;

/// Re-anchors the start of line `middle` of `line` repeated to `SIZE`
/// bytes, after a 2-byte line `#` is inserted at the top and the line ten lines below it is changed to `#`.
fn reanchor_within_the_budget(line: &str, what: &str) {
    let lines = SIZE / line.len();
    let middle = lines / 2;
    let old = line.repeat(lines);
    let below = (middle + 10) * line.len();
    let new = format!("#\n{}#\n{}", &old[..below], &old[below + line.len()..]);
    let (old, new) = (
        TextStore::from_bytes(old.as_bytes()),
        TextStore::from_bytes(new.as_bytes()),
    );
    let offset = middle * line.len();
    let mut answer = None;
    let round = || {
        let (found, took) = thread_time(|| re_anchor(&old, &new, &[], &[], offset));
        println!("re_anchor, {what}: {} ms, {BUILD}", took.as_millis());
        answer = Some(found);
        [took]
    };
    in_turns(1, round, |&[took]| took < BUDGET)
        .unwrap_or_else(|[took]| panic!("{took:?} for re_anchor, {what}, {BUILD}"));
    let (found, stage) = answer.expect("one round at least");
    assert_eq!(
        found,
        offset + 2,
        "{what}: the next line, the one nearest the old place shifted by the inserted line (stage {stage:?})"
    );
}

#[test]
fn re_anchoring_in_16_mib_of_equal_lines_stays_within_the_budget() {
    reanchor_within_the_budget("}\n", "equal lines");
}

#[test]
fn re_anchoring_in_16_mib_of_blank_lines_stays_within_the_budget() {
    reanchor_within_the_budget("\n", "blank lines");
}
