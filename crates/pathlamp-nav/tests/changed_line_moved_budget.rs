//! What it costs to find many places again in a file whose every line
//! changed and moved (changed-line-with-new-number, release 2).
//!
//! The bound is in times a [`reference`] measured beside it, not in
//! seconds, as in `full_history_budget.rs`.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hint::black_box;
use std::time::Duration;
use thread_time::thread_time;

use pathlamp_nav::ReAnchor;
use pathlamp_text::TextStore;

/// Measured 2026-12-24 before the story: 10 in a debug build, 9 in a release
/// build.
const TIMES: f64 = 40.0;

const LINES: usize = 20_000;

const PLACES: usize = 1000;

/// Lines that look alike, each with numbers of its own. In the new text
/// each has something at its end, and a line is added above every
/// hundredth.
fn texts() -> (String, String) {
    let (mut old, mut new) = (String::new(), String::new());
    for n in 0..LINES {
        let line = format!(
            "    let value_{n} = compute(input_{}, {});",
            n % 97,
            n * 7919 % 1009
        );
        writeln!(old, "{line}").unwrap();
        if n % 100 == 0 {
            writeln!(new, "    // part {}", n / 100).unwrap();
        }
        writeln!(new, "{line} // checked").unwrap();
    }
    (old, new)
}

/// The time to put every line of both texts in a map, and to look each up
/// again.
fn reference(old: &str, new: &str) -> Duration {
    thread_time(|| {
        let mut lines: HashMap<&str, Vec<usize>> = HashMap::new();
        for (n, line) in new.lines().enumerate() {
            lines.entry(line).or_default().push(n);
        }
        let found = old.lines().filter(|line| lines.contains_key(line));
        black_box(found.count());
    })
    .1
}

#[test]
fn places_in_a_file_whose_every_line_changed_and_moved_are_found_within_a_budget() {
    let (old, new) = texts();
    let (old, new) = (
        TextStore::from_bytes(old.as_bytes()),
        TextStore::from_bytes(new.as_bytes()),
    );
    let length = old.text().len();
    let round = || {
        let ((), took) = thread_time(|| {
            let places = ReAnchor::new(&old, &new, &[], &[]);
            for n in 0..PLACES {
                let _ = places.place(n * (length / PLACES) + 20);
            }
        });
        [took, reference(old.text(), new.text())]
    };
    let times = |[took, reference]: [Duration; 2]| took.as_secs_f64() / reference.as_secs_f64();
    let report = |pair: [Duration; 2]| {
        let [took, reference] = pair;
        format!(
            "{PLACES} places in {LINES} changed lines: {took:?}, {:.1} times {reference:?}",
            times(pair)
        )
    };
    match in_turns(3, round, |&pair| times(pair) < TIMES) {
        Ok(pair) => println!("{}", report(pair)),
        Err(pair) => panic!("{}, over {TIMES} times", report(pair)),
    }
}
