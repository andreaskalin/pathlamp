//! What two revisions of a line have in common between their common start
//! and their common end: the [runs](Run) of text that both have.
//!
//! * First the text that each has once: a block of [`BLOCK`] bytes that
//!   occurs in both, and in neither a second time, is the same text
//!   wherever it is now. It is followed in both directions as far as the
//!   two agree. (Records look alike: without this, the one after a record
//!   removed would be taken for it, and so on through the line.)
//! * What is left between two of those is walked from its start. Where the
//!   two differ, the next run begins at the nearest place after it where
//!   [`SEED`] bytes agree again, nearest counted in the bytes passed over
//!   in both. So of a text that repeats itself the next occurrence is
//!   taken.
//!
//! The cost grows with the length of the line, not with its square: the
//! blocks are found by a hash that is rolled over both texts once, and the
//! part searched for the next run doubles, up to [`WINDOW`] bytes, so that
//! most of it is passed over when one is found.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::lines::{common_end, common_start};

/// How long the blocks are that are looked for in the whole line.
const BLOCK: usize = 64;

/// The fewest bytes that are a run.
const SEED: usize = 16;

/// How far past a difference the next run is looked for.
const WINDOW: usize = 64 * 1024;

/// Text that both have: `len` bytes from `old` in the one, and from `new`
/// in the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Run {
    pub old: usize,
    pub new: usize,
    pub len: usize,
}

/// The runs of `old` and `new`, in the order of `old`. One that was moved
/// past another is not in order in `new`.
pub(crate) fn runs(old: &[u8], new: &[u8]) -> Vec<Run> {
    let mut runs = Vec::new();
    // Where the last run ends in both.
    let (mut a, mut b) = (0, 0);
    for (block, there) in blocks(old, new) {
        if block < a {
            continue;
        }
        let in_order = there >= b;
        let from = if in_order { b } else { 0 };
        let before = common_end(&old[a..block], &new[from..there]);
        let run = Run {
            old: block - before,
            new: there - before,
            len: before + common_start(&old[block..], &new[there..]),
        };
        if in_order {
            walk(old, new, (a, b), (run.old, run.new), &mut runs);
        }
        runs.push(run);
        (a, b) = (run.old + run.len, run.new + run.len);
    }
    walk(old, new, (a, b), (old.len(), new.len()), &mut runs);
    runs
}

/// Adds the runs between the places `from` and `to`, each one in both
/// texts.
fn walk(old: &[u8], new: &[u8], from: (usize, usize), to: (usize, usize), runs: &mut Vec<Run>) {
    let (old, new) = (&old[..to.0], &new[..to.1]);
    let (mut a, mut b) = from;
    while let Some((past_old, past_new)) = next(&old[a..], &new[b..]) {
        (a, b) = (a + past_old, b + past_new);
        let len = common_start(&old[a..], &new[b..]);
        runs.push(Run {
            old: a,
            new: b,
            len,
        });
        (a, b) = (a + len, b + len);
    }
}

/// How many bytes of `old` and of `new` are before the nearest text that
/// both have.
fn next(old: &[u8], new: &[u8]) -> Option<(usize, usize)> {
    let mut window = SEED;
    loop {
        let mut places = HashMap::new();
        for (at, seed) in new.windows(SEED).take(window).enumerate() {
            places.entry(seed).or_insert(at);
        }
        let mut best: Option<(usize, usize)> = None;
        for (at, seed) in old.windows(SEED).take(window).enumerate() {
            if best.is_some_and(|(a, b)| at >= a + b) {
                break;
            }
            if let Some(&place) = places.get(seed)
                && best.is_none_or(|(a, b)| at + place < a + b)
            {
                best = Some((at, place));
            }
        }
        if best.is_some() || window >= WINDOW.min(old.len().max(new.len())) {
            return best;
        }
        window *= 2;
    }
}

/// Where a block is in both texts, and how often.
#[derive(Default)]
struct Block {
    old: usize,
    new: usize,
    olds: usize,
    news: usize,
}

/// The places in both texts of the blocks of `old`, cut one after the
/// other, that each text has once; in the order of `old`.
fn blocks(old: &[u8], new: &[u8]) -> Vec<(usize, usize)> {
    if old.len().min(new.len()) < BLOCK {
        return Vec::new();
    }
    let mut known: HashMap<u64, Block, BuildHasherDefault<Hashed>> = HashMap::default();
    for (at, hash) in hashes(old) {
        if at % BLOCK == 0 {
            known.entry(hash).or_default();
        }
    }
    for (at, hash) in hashes(old) {
        if let Some(block) = known.get_mut(&hash) {
            block.old = at;
            block.olds += 1;
        }
    }
    for (at, hash) in hashes(new) {
        if let Some(block) = known.get_mut(&hash) {
            block.new = at;
            block.news += 1;
        }
    }
    let once = known.into_values().filter(|b| (b.olds, b.news) == (1, 1));
    let mut places: Vec<_> = once
        .map(|block| (block.old, block.new))
        // Two texts can have one hash.
        .filter(|&(a, b)| old[a..a + BLOCK] == new[b..b + BLOCK])
        .collect();
    places.sort_unstable();
    places
}

/// The hash of the [`BLOCK`] bytes at each place of `text`, which has as
/// many at least.
fn hashes(text: &[u8]) -> impl Iterator<Item = (usize, u64)> + '_ {
    /// An odd number with its bits spread.
    const BASE: u64 = 0x9e37_79b9_7f4a_7c15;
    let add = |hash: u64, byte: u8| hash.wrapping_mul(BASE).wrapping_add(u64::from(byte) + 1);
    let leaving = (0..BLOCK).fold(1u64, |power, _| power.wrapping_mul(BASE));
    let first = text[..BLOCK].iter().fold(0, |hash, &byte| add(hash, byte));
    let rest = text[BLOCK..].iter().zip(text);
    let rest = rest.scan(first, move |hash, (&enters, &leaves)| {
        let gone = (u64::from(leaves) + 1).wrapping_mul(leaving);
        *hash = add(*hash, enters).wrapping_sub(gone);
        Some(*hash)
    });
    std::iter::once(first).chain(rest).enumerate()
}

/// A hasher for keys that are hashes already.
#[derive(Default)]
struct Hashed(u64);

impl Hasher for Hashed {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(byte);
        }
    }

    fn write_u64(&mut self, hash: u64) {
        self.0 = hash ^ (hash >> 32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Record `n`: most of it is in every record.
    fn record(n: usize) -> String {
        let filler = "some words that every record has, ".repeat(3);
        format!("{{\"id\":{n},\"text\":\"{filler}\",\"end\":{n}}},")
    }

    fn line(records: impl IntoIterator<Item = usize>) -> String {
        records.into_iter().map(record).collect()
    }

    /// Where the start of record `n` of `old` is in `new`.
    fn moved(old: &str, new: &str, n: usize) -> Option<usize> {
        let at = old.find(&record(n)).unwrap();
        let runs = runs(old.as_bytes(), new.as_bytes());
        let run = runs.iter().find(|r| (r.old..r.old + r.len).contains(&at));
        run.map(|run| run.new + at - run.old)
    }

    #[test]
    fn a_record_removed_among_others_like_it_does_not_shift_those_after_it() {
        let old = line(10..40);
        let new = line((10..40).filter(|&n| n != 15)) + "x";
        for n in [12, 17, 20, 38] {
            assert_eq!(moved(&old, &new, n), new.find(&record(n)), "{n}");
        }
    }
}
