//! Edits above one line of a text of distinct lines, for the properties of
//! `changed_line_moved.rs` and its guards.

use proptest::prelude::*;

/// `count` characters from the one numbered `from`: no two texts of
/// different numbers have one in common.
pub fn characters(from: usize, count: usize) -> String {
    (0x4e00u32..)
        .filter_map(char::from_u32)
        .skip(from)
        .take(count)
        .collect()
}

/// Lines of characters that each occur once, with their endings.
fn distinct(from: usize, lines: &[usize], ending: &str) -> Vec<String> {
    let mut from = from;
    lines
        .iter()
        .map(|&length| {
            from += length;
            format!("{}{ending}", characters(from - length, length))
        })
        .collect()
}

/// An edit above one line, the target, and perhaps lines added below it.
#[derive(Debug, Clone)]
pub struct Edit {
    pub old: Vec<String>,
    /// The new lines before the one that stands for the target.
    pub above: Vec<String>,
    pub target: usize,
    pub below: usize,
    pub ending: &'static str,
}

impl Edit {
    /// The old text, the new one with `line` for the target, and the
    /// offset of the target line in each.
    pub fn texts(&self, line: &str) -> (String, String, usize, usize) {
        let old = self.old.concat();
        let above = self.above.concat();
        let after = self.old[self.target + 1..].concat();
        let below = distinct(9000, &vec![12; self.below], self.ending).concat();
        let new = format!("{above}{line}{}{after}{below}", self.ending);
        (
            old,
            new,
            self.old[..self.target].concat().len(),
            above.len(),
        )
    }
}

/// Lines added above the target, or lines removed there: never as many of
/// the one as of the other, so its number changes.
pub fn edit() -> impl Strategy<Value = Edit> {
    (
        prop::collection::vec(10usize..30, 4..30),
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
        1usize..8,
        any::<bool>(),
        0usize..4,
        prop::sample::select(vec!["\n", "\r\n"]),
    )
        .prop_map(|(lengths, target, place, count, removed, below, ending)| {
            let old = distinct(0, &lengths, ending);
            let target = 1 + target.index(old.len() - 1);
            let mut above = old[..target].to_vec();
            let place = place.index(target);
            if removed {
                let to = (place + count).min(target);
                above.drain(place..to);
            } else {
                let added = distinct(5000, &vec![15; count], ending);
                above.splice(place..place, added);
            }
            Edit {
                old,
                above,
                target,
                below,
                ending,
            }
        })
}
