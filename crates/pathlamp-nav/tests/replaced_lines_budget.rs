//! What it costs to find many places again on long lines that were all
//! replaced (typed-place-after-resize, release 2).
//!
//! The budget is for a debug build on a slow machine.

use std::time::{Duration, Instant};

use pathlamp_nav::ReAnchor;
use pathlamp_text::TextStore;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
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
    let places = ReAnchor::new(&old, &new, &[], &[]);
    let begun = Instant::now();
    for n in 0..LINES {
        let _ = places.place(n * length + length / 2);
    }
    let took = begun.elapsed();
    println!(
        "{LINES} places on lines of {length} bytes: {} ms",
        took.as_millis()
    );
    assert!(took < Duration::from_secs(8), "{took:?}");
}
