//! What two revisions of a line have in common between their common start
//! and their common end: the [runs](Run) of text that both have.
//!
//! The two are walked together. Where they differ, the nearest place after
//! it where [`SEED`] bytes agree again is where the next run begins,
//! nearest counted in the bytes passed over in both. So of a text that
//! repeats itself the next occurrence is taken.
//!
//! The walk looks at each byte a few times at most: the part searched for
//! the next run doubles, up to [`WINDOW`] bytes, and all of it but the last
//! step is passed over.

use std::collections::HashMap;

use crate::lines::common_start;

/// The fewest bytes that are a run.
pub(crate) const SEED: usize = 16;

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

/// The runs of `old` and `new`, in order.
pub(crate) fn runs(old: &[u8], new: &[u8]) -> Vec<Run> {
    let mut runs = Vec::new();
    let (mut a, mut b) = (0, 0);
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
    runs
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
