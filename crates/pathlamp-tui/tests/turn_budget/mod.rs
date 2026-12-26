//! Shared by the tests that put a bound on the time of a turn of the loop.
//!
//! A bound is in times a [`reference`] measured beside the turns, not in
//! seconds: GitHub's Intel Macs took 4.3 s for a turn that takes 0.5 s on
//! the development machine (2026-12-24). While a turn is too slow the run
//! is made again, and the fastest of each turn and of the reference over
//! all runs counts, since another program can take the machine for a while.

use std::hint::black_box;
use std::time::{Duration, Instant};

#[path = "../../../../test-support/in_turns.rs"]
mod in_turns;

use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use pathlamp_model::Document;
use pathlamp_text::TextStore;

use in_turns::in_turns;

pub const BUILD: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

/// The time to lay out 64 KiB of short lines that are not all ASCII, the
/// fastest of five: the work of the slowest turns, on the same machine under
/// the same load. No line is long enough to be cut in pieces, and no viewer
/// is asked, so a turn that lays out or measures too much of a long line
/// does not make it slower.
fn reference() -> Duration {
    let line = "na\u{ef}ve caf\u{e9} \u{6f22}\u{5b57} e\u{301} the lazy dog jumps 0123456789\n";
    let text = line.repeat(64 * 1024 / line.len());
    let document = Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()));
    let options = LayoutOptions::default();
    let run = || {
        let started = Instant::now();
        black_box(layout(&document, 100, &options, Glyphs::Unicode));
        started.elapsed()
    };
    (0..5).map(|_| run()).min().unwrap()
}

/// The turns of one run.
pub struct Turns {
    took: Vec<(String, Duration)>,
}

impl Turns {
    /// Notes that the turn `what` took `took`.
    pub fn took(&mut self, what: &str, took: Duration) {
        self.took.push((what.to_owned(), took));
    }
}

/// Makes `run`, which starts from a new viewer, until each of its turns took
/// less than `bound` times the [`reference`], the fastest of each over the
/// runs.
pub fn within(bound: f64, mut run: impl FnMut(&mut Turns)) {
    let mut names = Vec::new();
    let round = || {
        // The reference first, then the turns.
        let mut times = vec![reference()];
        let mut turns = Turns { took: Vec::new() };
        run(&mut turns);
        names = turns.took.iter().map(|(what, _)| what.clone()).collect();
        times.extend(turns.took.iter().map(|&(_, took)| took));
        times
    };
    let times = |took: Duration, reference: Duration| took.as_secs_f64() / reference.as_secs_f64();
    let fastest = in_turns(1, round, |fastest: &Vec<Duration>| {
        let reference = fastest[0];
        fastest[1..]
            .iter()
            .all(|&took| times(took, reference) < bound)
    });
    let (Ok(took) | Err(took)) = &fastest;
    let reference = took[0];
    let lines: Vec<String> = names
        .iter()
        .zip(&took[1..])
        .map(|(what, &took)| {
            let times = times(took, reference);
            format!("{what}: {took:.1?}, {times:.2} times {reference:.1?}, {BUILD}")
        })
        .collect();
    for line in &lines {
        println!("{line}");
    }
    assert!(
        fastest.is_ok(),
        "a turn was {bound} times the reference or more in each run: {lines:#?}"
    );
}
