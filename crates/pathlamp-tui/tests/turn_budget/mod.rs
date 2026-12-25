//! Shared by the tests that put a bound on the time of a turn of the loop.
//!
//! A bound is in times a [`reference`] measured beside the turns, not in
//! seconds: GitHub's Intel Macs took 4.3 s for a turn that takes 0.5 s on
//! the development machine (2026-12-24). A run with a turn that is too slow
//! is made again, twice at most, since another program can take the machine
//! for a while.

use std::hint::black_box;
use std::time::{Duration, Instant};

use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use pathlamp_model::Document;
use pathlamp_text::TextStore;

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

/// The turns of one run, each compared with the bound.
pub struct Turns {
    reference: Duration,
    bound: f64,
    slow: Vec<String>,
}

impl Turns {
    /// Notes that the turn `what` took `took`.
    pub fn took(&mut self, what: &str, took: Duration) {
        let times = took.as_secs_f64() / self.reference.as_secs_f64();
        let turn = format!(
            "{what}: {took:.1?}, {times:.2} times {:.1?}, {BUILD}",
            self.reference
        );
        println!("{turn}");
        if times >= self.bound {
            self.slow.push(turn);
        }
    }
}

/// Makes `run`, which starts from a new viewer, until each of its turns took
/// less than `bound` times the [`reference`], three times at most.
pub fn within(bound: f64, mut run: impl FnMut(&mut Turns)) {
    let mut slow = Vec::new();
    for _ in 0..3 {
        let mut turns = Turns {
            reference: reference(),
            bound,
            slow: Vec::new(),
        };
        run(&mut turns);
        if turns.slow.is_empty() {
            return;
        }
        slow.push(turns.slow.join("; "));
    }
    panic!("each run had a turn of {bound} times the reference or more: {slow:#?}");
}
