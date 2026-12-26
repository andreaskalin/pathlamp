//! A reload finds every place of a full history again (release 2,
//! reanchor-repeated-line): 1000 entries, each with the top line of its
//! view, in 1 MiB of code whose `}` and blank lines repeat thousands of
//! times. The entries are put in the history without opening the file for
//! each, and found again as `doc.reload` does it.
//!
//! The bounds are in times a [`reference`] measured beside them, not in
//! seconds: on 2026-12-24 one of GitHub's Intel Macs took 6.5 s in a debug
//! build for what took 1.3 s here. Measured the same day, debug and release:
//!
//! | | now | each line found by its text alone, for each place |
//! |---|---|---|
//! | changed at both ends | 2 to 3, 2 to 3 | 89, 208 |
//! | changed on every other line | 28 to 30, 10 | 206, 108 |
//! | unchanged | 0.1, 0.1 | |
//!
//! The right column is the algorithm before lines were told apart by their
//! neighbours (the parent of commit 041754fd).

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

use pathlamp_model::{Location, View};
use pathlamp_nav::{HistoryStack, ReAnchor};
use pathlamp_text::{PosSpec, TextStore};

/// For a file changed at both ends.
const ENDS: f64 = 20.0;

/// For a file changed on every other line.
const EVERY_OTHER: f64 = if cfg!(debug_assertions) { 75.0 } else { 35.0 };

/// For a reload that changed nothing: no line is looked up.
const UNCHANGED: f64 = 2.0;

const SIZE: usize = 1024 * 1024;

const ENTRIES: usize = 1000;

const PATH: &str = "/a.rs";

fn code() -> String {
    let mut text = String::new();
    let mut n = 0;
    while text.len() < SIZE {
        writeln!(
            text,
            "fn f{n}(x: u32) -> u32 {{\n    if x > 1 {{\n        return g{n}(x);\n    }}\n    x\n}}\n"
        )
        .unwrap();
        n += 1;
    }
    text
}

/// A full history of places spread over `text`, on every kind of line.
fn history(text: &TextStore) -> HistoryStack {
    let mut history = HistoryStack::default();
    let mut previous = None;
    for n in 0..ENTRIES {
        let line = 10 + n * (text.line_count() / ENTRIES - 1) + n % 5;
        let pos = text.resolve(&PosSpec::at_line_col(line, 1)).unwrap();
        let mut place = Location::new(PATH, pos);
        place.view = Some(View {
            top_line: line - 9,
            hscroll: 0,
            ..View::default()
        });
        history.push(previous.replace(place.clone()), place);
    }
    assert_eq!(history.entries().len(), ENTRIES);
    history
}

/// The time to put every line of both texts in a map, and to look each up
/// again: work of the same kind, on the same machine under the same load.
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

/// Finds a full history of `old` again in `new` within `budget` times the
/// [`reference`]; how many lines each entry moved by.
fn moved_by(what: &str, old: &str, new: &str, budget: f64) -> Vec<isize> {
    let (old, new) = (
        TextStore::from_bytes(old.as_bytes()),
        TextStore::from_bytes(new.as_bytes()),
    );
    let history = history(&old);
    let line = |l: &Location| l.pos.line.cast_signed();
    let before: Vec<isize> = history.entries().iter().map(line).collect();
    let mut moved = history.clone();
    let round = || {
        moved = history.clone();
        let ((), took) = thread_time(|| {
            let places = ReAnchor::new(&old, &new, &[], &[]);
            moved.map_path(PATH, |location| places.location(location).0);
        });
        [took, reference(old.text(), new.text())]
    };
    let times = |[took, reference]: [Duration; 2]| took.as_secs_f64() / reference.as_secs_f64();
    let fastest = in_turns(3, round, |&pair| times(pair) < budget);
    let report = |pair: [Duration; 2]| {
        let [took, reference] = pair;
        format!(
            "{ENTRIES} entries, {what}: {took:?}, {:.1} times {reference:?}",
            times(pair)
        )
    };
    match fastest {
        Ok(pair) => println!("{}", report(pair)),
        Err(pair) => panic!("{}", report(pair)),
    }
    let history = moved;
    let after = history.entries().iter().map(line);
    after.zip(before).map(|(a, b)| a - b).collect()
}

#[test]
fn a_full_history_between_two_edits_is_found_within_the_budget() {
    let old = code();
    let new = format!("// one\n// two\n{old}// end\n").replacen("fn f0(", "fn first(", 1);
    let moved = moved_by("changed at both ends", &old, &new, ENDS);
    assert!(moved.iter().all(|&by| by == 2), "{moved:?}");
}

#[test]
fn a_full_history_of_a_rewritten_file_is_found_within_the_budget() {
    let old = code();
    let new: String = old
        .lines()
        .enumerate()
        .map(|(n, line)| match n % 2 {
            0 => format!("{line} // {n}\n"),
            _ => format!("{line}\n"),
        })
        .collect();
    moved_by("changed on every other line", &old, &new, EVERY_OTHER);
}

#[test]
fn a_full_history_of_an_unchanged_file_costs_next_to_nothing() {
    let old = code();
    let moved = moved_by("unchanged", &old, &old, UNCHANGED);
    assert!(moved.iter().all(|&by| by == 0), "{moved:?}");
}
