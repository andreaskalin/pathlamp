//! What it costs to find many places again on long lines that were all
//! replaced (typed-place-after-resize, release 2).
//!
//! The bound is in times a [`reference`] measured beside it, not in seconds:
//! GitHub's Intel Macs took 5.6 to 10.2 s for what took 1.5 s here
//! (2026-12-24).

use std::collections::HashSet;
use std::hint::black_box;
use std::time::{Duration, Instant};

use pathlamp_nav::ReAnchor;
use pathlamp_text::TextStore;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

/// The time to put every eighth piece of sixteen bytes of both texts in a
/// set: work of the same kind, on the same machine under the same load. The
/// fastest of three.
fn reference(old: &TextStore, new: &TextStore) -> Duration {
    let run = || {
        let started = Instant::now();
        let pieces = |text| TextStore::text(text).as_bytes().windows(16).step_by(8);
        let set: HashSet<&[u8]> = pieces(old).chain(pieces(new)).collect();
        black_box(set.len());
        started.elapsed()
    };
    (0..3).map(|_| run()).min().unwrap()
}

/// Numbers that look random, the same ones in each run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// A log whose lines are all replaced: each place is on a line of its own,
/// which is compared with the one that has its number now.
#[test]
fn places_on_long_lines_that_were_all_replaced_are_found_within_a_budget() {
    const LINES: usize = 300;
    /// 9 in a debug build and 4 in a release build; before a line with too
    /// little in common was left alone, 97 and 34.
    const TIMES: f64 = if cfg!(debug_assertions) { 30.0 } else { 12.0 };
    let mut numbers = Numbers(0x0123_4567_89ab);
    let mut log = |day: &str| -> String {
        (0..LINES)
            .map(|n| {
                let blob: String = (0..1000)
                    .map(|_| format!("{:016x}", numbers.next()))
                    .collect();
                format!("{{\"at\":\"{day} {n}\",\"blob\":\"{blob}\"}}\n")
            })
            .collect()
    };
    let (old, new) = (store(&log("monday")), store(&log("tuesday")));
    let length = old.text().len() / LINES;
    let reference = reference(&old, &new);
    // A run that is too slow is made again, twice at most.
    let within = (0..3).any(|_| {
        let places = ReAnchor::new(&old, &new, &[], &[]);
        let begun = Instant::now();
        for n in 0..LINES {
            let _ = places.place(n * length + length / 2);
        }
        let took = begun.elapsed();
        let times = took.as_secs_f64() / reference.as_secs_f64();
        println!(
            "{LINES} places on lines of {length} bytes: {took:?}, {times:.1} times {reference:?}"
        );
        times < TIMES
    });
    assert!(
        within,
        "each run took more than {TIMES} times {reference:?}"
    );
}
