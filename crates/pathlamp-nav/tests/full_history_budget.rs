//! A reload finds every place of a full history again (release 2,
//! reanchor-repeated-line): 1000 entries, each with the top line of its
//! view, in 1 MiB of code whose `}` and blank lines repeat thousands of
//! times. The entries are put in the history without opening the file for
//! each, and found again as `doc.reload` does it.
//!
//! The bound is below what the same places took before lines were told
//! apart by their neighbours: 4.9 s in a debug build and 0.57 s in a
//! release build.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use pathlamp_model::{Location, View};
use pathlamp_nav::{HistoryStack, ReAnchor};
use pathlamp_text::{PosSpec, TextStore};

const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(4000)
} else {
    Duration::from_millis(400)
};

/// For a reload that changed nothing: no line is looked up.
const UNCHANGED: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(400)
} else {
    Duration::from_millis(40)
};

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
        });
        history.push(previous.replace(place.clone()), place);
    }
    assert_eq!(history.entries().len(), ENTRIES);
    history
}

/// Finds a full history of `old` again in `new` within `budget`; how many
/// lines each entry moved by.
fn moved_by(what: &str, old: &str, new: &str, budget: Duration) -> Vec<isize> {
    let (old, new) = (
        TextStore::from_bytes(old.as_bytes()),
        TextStore::from_bytes(new.as_bytes()),
    );
    let mut history = history(&old);
    let line = |l: &Location| l.pos.line.cast_signed();
    let before: Vec<isize> = history.entries().iter().map(line).collect();
    let started = Instant::now();
    let places = ReAnchor::new(&old, &new, &[], &[]);
    history.map_path(PATH, |location| places.location(location).0);
    let took = started.elapsed();
    println!("{ENTRIES} entries, {what}: {took:?}");
    assert!(took < budget, "{took:?} for {what}");
    let after = history.entries().iter().map(line);
    after.zip(before).map(|(a, b)| a - b).collect()
}

#[test]
fn a_full_history_between_two_edits_is_found_within_the_budget() {
    let old = code();
    let new = format!("// one\n// two\n{old}// end\n").replacen("fn f0(", "fn first(", 1);
    let moved = moved_by("changed at both ends", &old, &new, BUDGET);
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
    moved_by("changed on every other line", &old, &new, BUDGET);
}

#[test]
fn a_full_history_of_an_unchanged_file_costs_next_to_nothing() {
    let old = code();
    let moved = moved_by("unchanged", &old, &old, UNCHANGED);
    assert!(moved.iter().all(|&by| by == 0), "{moved:?}");
}
