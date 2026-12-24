//! What two revisions of a line have in common between their common start
//! and their common end: the [runs](Run) of text that both have.
//!
//! * First the text that each has once: a block of [`BLOCK`] bytes that
//!   occurs in both, and in neither a second time, is the same text
//!   wherever it is now. It is followed in both directions as far as the
//!   two agree. (Records look alike: without this, the one after a record
//!   removed would be taken for it, and so on through the line.)
//! * Of those runs, the ones that keep their order in both are the
//!   [frame](frame) of the line: of all such sets the one with the most
//!   text. The others were moved.
//! * What is left between two neighbours of the frame, without the runs
//!   that were moved, is [walked](walk) from its start. Where the two
//!   differ, the next run begins at the nearest place after it where
//!   [`SEED`] bytes agree again, nearest counted in the bytes passed over
//!   in both. So of a text that repeats itself the next occurrence is
//!   taken.
//!
//! The cost is bounded by the length of the two lines, whatever is in them
//! (times a logarithm, for the frame). The blocks are found by a hash that
//! is rolled over both texts once. The parts walked do not overlap in
//! either text, as the frame is in order in both. Within one of them the
//! part searched for the next run doubles, up to [`WINDOW`] bytes, so most of it is passed over
//! when a run is found; when none is, the walk ends there.

use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, Hasher, RandomState};
use std::ops::Range;

use crate::lines::{common_end, common_start};

/// How long the blocks are that are looked for in the whole line.
const BLOCK: usize = 64;

/// The fewest bytes that are a run.
const SEED: usize = 16;

/// How far past a difference the next run is looked for.
const WINDOW: usize = 64 * 1024;

/// The same in two lines that have no block in common: they are most often
/// two different lines.
const NEAR: usize = 4 * 1024;

/// Text that both have: `len` bytes from `old` in the one, and from `new`
/// in the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Run {
    pub old: usize,
    pub new: usize,
    pub len: usize,
}

impl Run {
    /// Where the run ends in the old text and in the new one.
    fn end(self) -> (usize, usize) {
        (self.old + self.len, self.new + self.len)
    }

    /// The run without its first `by` bytes.
    fn past(self, by: usize) -> Run {
        Run {
            old: self.old + by,
            new: self.new + by,
            len: self.len - by,
        }
    }
}

/// The runs of two texts, in the order of the old one.
#[derive(Debug, Default)]
pub(crate) struct Runs {
    /// All of them; they do not overlap in the old text.
    all: Vec<Run>,
    /// Those that are in the same order in the new text.
    in_order: Vec<Run>,
}

impl Runs {
    pub fn of(old: &[u8], new: &[u8]) -> Runs {
        let Blocks { places, shared } = Blocks::of(old, new);
        let window = if shared { WINDOW } else { NEAR };
        let once = once(old, new, places);
        let (frame, moved) = frame(&once);
        let taken_old: Vec<_> = moved.iter().map(|run| run.old..run.end().0).collect();
        let mut taken_new: Vec<_> = moved.iter().map(|run| run.new..run.end().1).collect();
        taken_new.sort_unstable_by_key(|range| range.start);
        let mut walked = Vec::new();
        let mut in_order = Vec::new();
        let mut from = (0, 0);
        let end = Run {
            old: old.len(),
            new: new.len(),
            len: 0,
        };
        for run in frame.into_iter().chain([end]) {
            let begun = walked.len();
            let old = Rest::of(old, from.0..run.old, &taken_old);
            let new = Rest::of(new, from.1..run.new, &taken_new);
            walk(&old, &new, window, &mut walked);
            in_order.extend_from_slice(&walked[begun..]);
            in_order.push(run);
            from = run.end();
        }
        let mut all = once;
        all.append(&mut walked);
        all.sort_unstable_by_key(|run| run.old);
        Runs { all, in_order }
    }

    /// How many bytes they are.
    pub fn len(&self) -> usize {
        self.all.iter().map(|run| run.len).sum()
    }

    /// Where the byte at `at` of the old text is in the new one, and
    /// whether it is there; else that is where the change it is in starts,
    /// right after the last run before it that is in order.
    pub fn place(&self, at: usize) -> (usize, bool) {
        let before = |runs: &[Run]| {
            let count = runs.partition_point(|run| run.old <= at);
            count.checked_sub(1).map(|last| runs[last])
        };
        match before(&self.all) {
            Some(run) if at < run.end().0 => (run.new + at - run.old, true),
            _ => (before(&self.in_order).map_or(0, |run| run.end().1), false),
        }
    }
}

/// The runs around the blocks at `places` in both texts, in the order of
/// `old`.
fn once(old: &[u8], new: &[u8], places: Vec<(usize, usize)>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (block, there) in places {
        let (a, b) = runs.last().map_or((0, 0), |last| last.end());
        if block < a {
            continue;
        }
        let from = if there >= b { b } else { 0 };
        let before = common_end(&old[a..block], &new[from..there]);
        runs.push(Run {
            old: block - before,
            new: there - before,
            len: before + common_start(&old[block..], &new[there..]),
        });
    }
    runs
}

/// The runs of `once` that are in order in both texts, and the others. Of
/// all such choices the one with the most text. Two runs can share a few
/// bytes of the new text where they meet; those are the first one's.
fn frame(once: &[Run]) -> (Vec<Run>, Vec<Run>) {
    let mut ends: Vec<usize> = once.iter().map(|run| run.end().1).collect();
    ends.sort_unstable();
    // The most text of a choice that ends with one of the first runs of the
    // new text, and that run: a tree of the best of ever longer parts.
    let mut best: Vec<Option<(usize, usize)>> = vec![None; ends.len() + 1];
    let mut before = Vec::with_capacity(once.len());
    for (at, run) in once.iter().enumerate() {
        let rank = ends.partition_point(|&end| end < run.end().1);
        let mut found: Option<(usize, usize)> = None;
        let mut part = rank;
        while part > 0 {
            found = found.max(best[part]);
            part &= part - 1;
        }
        before.push(found.map(|(_, last)| last));
        let text = run.len + found.map_or(0, |(text, _)| text);
        let mut part = rank + 1;
        while part < best.len() {
            best[part] = best[part].max(Some((text, at)));
            part += part & part.wrapping_neg();
        }
        best[0] = best[0].max(Some((text, at)));
    }
    let mut chosen = vec![false; once.len()];
    let mut next = best[0].map(|(_, last)| last);
    while let Some(at) = next {
        chosen[at] = true;
        next = before[at];
    }
    let (mut frame, mut moved) = (Vec::new(), Vec::new());
    let mut end = 0usize;
    for (&run, chosen) in once.iter().zip(chosen) {
        if chosen {
            let run = run.past(end.saturating_sub(run.new).min(run.len));
            end = run.end().1;
            frame.push(run);
        } else {
            moved.push(run);
        }
    }
    (frame, moved)
}

/// A part of a text without the ranges of it that are taken, put together.
struct Rest {
    text: Vec<u8>,
    /// Where each piece starts in `text`, and where in the whole text.
    pieces: Vec<(usize, usize)>,
}

impl Rest {
    /// `taken` is in the order of the text.
    fn of(text: &[u8], part: Range<usize>, taken: &[Range<usize>]) -> Rest {
        let mut rest = Rest {
            text: Vec::new(),
            pieces: Vec::new(),
        };
        let mut from = part.start;
        let first = taken.partition_point(|range| range.end <= part.start);
        let within = taken[first..].iter().take_while(|r| r.start < part.end);
        for range in within.cloned().chain(std::iter::once(part.end..part.end)) {
            if from < range.start {
                rest.pieces.push((rest.text.len(), from));
                rest.text.extend_from_slice(&text[from..range.start]);
            }
            from = from.max(range.end);
        }
        rest
    }

    /// Where the byte at `at` is in the whole text, and how many bytes of
    /// its piece begin there.
    fn whole(&self, at: usize) -> (usize, usize) {
        let next = self.pieces.partition_point(|&(start, _)| start <= at);
        let (start, whole) = self.pieces[next - 1];
        let end = self
            .pieces
            .get(next)
            .map_or(self.text.len(), |piece| piece.0);
        (whole + at - start, end - at)
    }
}

/// Adds the runs of the two parts, in order, each looked for up to `window`
/// bytes past the last.
fn walk(old: &Rest, new: &Rest, window: usize, runs: &mut Vec<Run>) {
    let (mut a, mut b) = (0, 0);
    while let Some((past_old, past_new)) = next(&old.text[a..], &new.text[b..], window) {
        (a, b) = (a + past_old, b + past_new);
        let mut len = common_start(&old.text[a..], &new.text[b..]);
        while len > 0 {
            let ((old, left), (new, room)) = (old.whole(a), new.whole(b));
            let piece = len.min(left).min(room);
            runs.push(Run {
                old,
                new,
                len: piece,
            });
            (a, b, len) = (a + piece, b + piece, len - piece);
        }
    }
}

/// How many bytes of `old` and of `new` are before the nearest text that
/// both have, up to `most` bytes away.
fn next(old: &[u8], new: &[u8], most: usize) -> Option<(usize, usize)> {
    if old.len().min(new.len()) < SEED {
        return None;
    }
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
        if best.is_some() || window >= most.min(old.len().max(new.len())) {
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

/// The blocks of `old`, cut one after the other, in both texts.
struct Blocks {
    /// The places of those that each text has once, in the order of `old`.
    places: Vec<(usize, usize)>,
    /// Whether `new` has any of them, once or more.
    shared: bool,
}

impl Blocks {
    fn of(old: &[u8], new: &[u8]) -> Blocks {
        if old.len().min(new.len()) < BLOCK {
            return Blocks {
                places: Vec::new(),
                shared: false,
            };
        }
        // Another one each time, so that no text is made to have hashes that
        // are slow to look up.
        let base = RandomState::new().hash_one(BLOCK) | 1;
        let mut known: HashMap<u64, Block, BuildHasherDefault<Hashed>> = HashMap::default();
        for (at, hash) in hashes(old, base) {
            if at % BLOCK == 0 {
                known.entry(hash).or_default();
            }
        }
        for (at, hash) in hashes(old, base) {
            if let Some(block) = known.get_mut(&hash) {
                block.old = at;
                block.olds += 1;
            }
        }
        for (at, hash) in hashes(new, base) {
            if let Some(block) = known.get_mut(&hash) {
                block.new = at;
                block.news += 1;
            }
        }
        let shared = known.values().any(|block| block.news > 0);
        let once = known.into_values().filter(|b| (b.olds, b.news) == (1, 1));
        let mut places: Vec<_> = once
            .map(|block| (block.old, block.new))
            // Two texts can have one hash.
            .filter(|&(a, b)| old[a..a + BLOCK] == new[b..b + BLOCK])
            .collect();
        places.sort_unstable();
        Blocks { places, shared }
    }
}

/// The hash of the [`BLOCK`] bytes at each place of `text`, which has as
/// many at least. `base` is an odd number.
fn hashes(text: &[u8], base: u64) -> impl Iterator<Item = (usize, u64)> + '_ {
    let add = move |hash: u64, byte: u8| hash.wrapping_mul(base).wrapping_add(u64::from(byte) + 1);
    let leaving = (0..BLOCK).fold(1u64, |power, _| power.wrapping_mul(base));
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
        let (place, found) = Runs::of(old.as_bytes(), new.as_bytes()).place(at);
        found.then_some(place)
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
