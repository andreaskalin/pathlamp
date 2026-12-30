//! Which line of a new revision is a given line of the old one.
//!
//! A line is told from its twins, the other lines with the same text, by
//! the lines around it:
//!
//! * The whole lines the two texts have in common at the top and at the
//!   bottom are compared byte for byte. Such a line
//!   [stays](Lines::settled) where it is, at the top with its number and
//!   at the bottom moved with the end of the text. When more changed than
//!   one block added or removed, those nearest to the change do not count.
//! * Any other line is looked up by its text among the lines in between.
//!   Of its occurrences there, the one whose neighbours
//!   [agree](Agreement) best is taken, and of equally good ones the one
//!   nearest to where the line is [expected](Lines::expected). One that
//!   agrees better with another old line is that line, and is passed
//!   over.
//! * Without a neighbour in common an occurrence is the line only when
//!   its text occurs once in each text: then it was moved, or
//!   everything around it was edited.
//!
//! Lines are compared without the whitespace around them, and by their
//! first [`SNIPPET_MAX`](crate::anchor::SNIPPET_MAX) bytes. They are
//! counted from 0 here.

use std::cell::OnceCell;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;

use pathlamp_text::{PosSpec, TextStore};

use crate::anchor::{floor_boundary, snippet_of};

/// How many lines on either side of a line are compared.
const NEAR: usize = 8;

/// How many occurrences of a line are looked at, nearest first: a bound
/// for a text of millions of equal lines.
const OCCURRENCES: usize = 10_000;

/// How many of the best occurrences of a line are tried before it counts
/// as gone, when each turns out to be another line.
const CONTENDERS: usize = 16;

/// How far from a line a line that was certainly kept is looked for.
const WALK: usize = 1000;

/// How well the neighbours of an occurrence agree with the old line's,
/// compared in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Agreement {
    /// On how many sides the line next to it is the same.
    sides: usize,
    /// Whether the line is the same past the bytes compared too.
    whole: bool,
    /// How many lines in a row are the same, both sides added. The edge
    /// of the text right beside both lines counts as one.
    lines: usize,
}

impl Agreement {
    const FULL: Agreement = Agreement {
        sides: 2,
        whole: true,
        lines: 2 * NEAR,
    };
}

/// The line found for an old one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Found {
    pub line: usize,
    /// Whether a neighbour is still beside it; otherwise it is known by
    /// its text alone.
    pub beside: bool,
}

/// Two revisions of a text and what finding a line again needs to know
/// about them. Making one compares the texts once; the index of the lines
/// is made when a line first needs it, or by [`Lines::whole`]. It keeps the
/// texts and can be made on another thread than the one that looks for places
/// with it ([`ReAnchor::with`](crate::ReAnchor::with)).
pub struct Lines {
    old: TextStore,
    new: TextStore,
    /// How many whole lines are the same at the top of both texts, and
    /// at the bottom. In a text that repeats itself the two overlap.
    top: usize,
    bottom: usize,
    index: OnceCell<Index>,
}

impl Lines {
    pub(crate) fn new(old: &TextStore, new: &TextStore) -> Self {
        let (top, bottom) = common_lines(old, new);
        Lines {
            old: old.clone(),
            new: new.clone(),
            top,
            bottom,
            index: OnceCell::new(),
        }
    }

    /// With everything made now that takes the longer the longer the texts
    /// are, whether a line will need it or not.
    pub fn whole(old: &TextStore, new: &TextStore) -> Self {
        let lines = Lines::new(old, new);
        let index = lines.index();
        index.outside(old, new);
        lines
    }

    /// Whether these are the lines of the very texts `old` and `new`.
    pub(crate) fn are_of(&self, old: &TextStore, new: &TextStore) -> bool {
        self.old.is_same(old) && self.new.is_same(new)
    }

    /// The line of the new text that is `line` of the old one, if it
    /// still has it.
    pub(crate) fn find(&self, line: usize) -> Option<Found> {
        if let Some(line) = self.settled(line) {
            return Some(Found { line, beside: true });
        }
        let id = self.index().old.id(line)?;
        let mut best = Vec::new();
        let expected = self.expected(line);
        for there in nearest(self.index().new.places(id), expected) {
            let agreement = self.agreement(line, there);
            if agreement.lines > 0 {
                best.push((agreement, there));
            }
            if agreement == Agreement::FULL {
                break;
            }
        }
        // Stable: of equally good ones the nearest stays first.
        best.sort_by_key(|&(agreement, _)| Reverse(agreement));
        let own = best
            .iter()
            .take(CONTENDERS)
            .find(|&&(agreement, there)| !self.belongs_to_another(there, line, id, agreement));
        if let Some(&(_, line)) = own {
            return Some(Found { line, beside: true });
        }
        self.moved(id).map(|line| Found {
            line,
            beside: false,
        })
    }

    /// The lines of the new text that may be `line`, which was not found,
    /// changed. Only lines [new](Self::is_new) in the text:
    ///
    /// * the one as far below the nearest kept line above as `line` was: its
    ///   number moved by what was added or removed above that one;
    /// * the one as far above the nearest kept line below: when lines were
    ///   added or removed right above `line`;
    /// * the one right below the kept line above: when all between the two
    ///   was removed, and nothing below `line` tells;
    /// * the one with its number.
    ///
    /// Those between the two kept lines come first, each part in this order.
    pub(crate) fn in_its_place(&self, line: usize) -> Vec<usize> {
        let above = self.kept_above(line);
        let below = self.kept_below(line);
        let candidates = [
            above.map(|(kept, place)| place + line - kept),
            below.and_then(|(kept, place)| place.checked_sub(kept - line)),
            Some(above.map_or(0, |(_, place)| place + 1)),
            Some(line),
        ];
        let mut places = Vec::with_capacity(candidates.len());
        for there in candidates.into_iter().flatten() {
            if !places.contains(&there) && self.is_new(there) {
                places.push(there);
            }
        }
        let outside = |there: usize| {
            above.is_some_and(|(_, place)| there <= place)
                || below.is_some_and(|(_, place)| there >= place)
        };
        places.sort_by_key(|&there| outside(there));
        places
    }

    /// Whether the text of the new line `there` is that of no old line.
    pub(crate) fn is_new(&self, there: usize) -> bool {
        let index = self.index();
        index.new.id(there).is_some_and(|id| {
            index.old.places(id).is_empty() && !index.outside(&self.old, &self.new)[id as usize]
        })
    }

    /// The place `line` has as one in common at the top or the bottom,
    /// when that is sure. The top comes first: nothing above the line
    /// changed.
    ///
    /// When one block added or removed is all that changed, every line in
    /// common is sure. Otherwise the one right above a change can have
    /// moved, so at the top its neighbour below must be in common too. At
    /// the bottom the lines right below a change can be the end of a block
    /// added below `line` that ends the same, so [`NEAR`] lines above it
    /// must be in common.
    fn settled(&self, line: usize) -> Option<usize> {
        let (old, new) = (self.old.line_count(), self.new.line_count());
        let one_block = self.top + self.bottom >= old.min(new);
        let (below, above) = if one_block { (0, 0) } else { (1, NEAR) };
        // The place after the last line ending is a line here too, one past
        // the last, and goes with the last line. At the top that place is
        // certain to be there only when more lines follow.
        if line + below < self.top || self.top == old && old < new {
            return Some(line);
        }
        let at_bottom = self.bottom > 0 && line >= old - self.bottom + above;
        at_bottom.then(|| line + new - old)
    }

    /// Whether the new line `there`, which agrees with `line` as
    /// `agreement` says, agrees better with another old line of the same
    /// text: then it is that one. Not when it is `line` as one of the
    /// lines in common at the top or the bottom, which were compared
    /// byte for byte.
    fn belongs_to_another(&self, there: usize, line: usize, id: u32, agreement: Agreement) -> bool {
        let (old, new) = (self.old.line_count(), self.new.line_count());
        let in_common = line < self.top && there == line
            || line >= old - self.bottom && there == line + new - old;
        let about = (there + old).saturating_sub(new);
        !in_common
            && agreement < Agreement::FULL
            && nearest(self.index().old.places(id), about)
                .any(|other| other != line && self.agreement(other, there) > agreement)
    }

    /// Where a line with no neighbour left is: at its one occurrence,
    /// when the old text had it once too. A blank line has no text to be
    /// known by.
    fn moved(&self, id: u32) -> Option<usize> {
        let index = self.index();
        let &[there] = index.new.places(id) else {
            return None;
        };
        let once = index.old.places(id).len() == 1;
        let text = index.texts[id as usize].text(&self.old, &self.new);
        let known = once && !text.is_empty() && !index.outside(&self.old, &self.new)[id as usize];
        known.then_some(there as usize)
    }

    /// Where `line` should be in the new text: its place moved by what was
    /// inserted or removed above it. The nearest line that was certainly
    /// kept tells: one of those in common at the top or the bottom, or one
    /// that both texts have once.
    fn expected(&self, line: usize) -> usize {
        let (count, other) = (self.old.line_count(), self.new.line_count());
        for away in 0..WALK {
            if let Some(place) = line.checked_sub(away).and_then(|near| self.kept(near)) {
                return place + away;
            }
            if let Some(place) = self.kept(line + away) {
                return place.saturating_sub(away);
            }
        }
        (line + other).saturating_sub(count)
    }

    /// The place of the old line `near` when it was certainly kept.
    fn kept(&self, near: usize) -> Option<usize> {
        let (count, other) = (self.old.line_count(), self.new.line_count());
        if near >= count {
            return None;
        }
        if near < self.top {
            return Some(near);
        }
        if near >= count - self.bottom {
            return Some(near + other - count);
        }
        let index = self.index();
        let id = index.old.id(near)?;
        match (index.old.places(id), index.new.places(id)) {
            (&[_], &[place]) => Some(place as usize),
            _ => None,
        }
    }

    /// The nearest line above `line` that was certainly kept, and its place.
    fn kept_above(&self, line: usize) -> Option<(usize, usize)> {
        let mut near = (line.saturating_sub(WALK)..line).rev();
        near.find_map(|near| Some((near, self.kept(near)?)))
    }

    /// The nearest line below `line` that was certainly kept, and its place.
    /// The end of the text counts as one.
    fn kept_below(&self, line: usize) -> Option<(usize, usize)> {
        let (count, other) = (self.old.line_count(), self.new.line_count());
        (line + 1..=count.min(line + WALK)).find_map(|near| {
            let place = if near == count {
                Some(other)
            } else {
                self.kept(near)
            };
            Some((near, place?))
        })
    }

    /// How well the neighbours of `here` in the old text and `there` in
    /// the new one agree.
    fn agreement(&self, here: usize, there: usize) -> Agreement {
        let index = self.index();
        let side = |step: fn(usize, usize) -> Option<usize>| {
            for away in 1..=NEAR {
                let old = step(here, away).and_then(|line| index.old.id(line));
                let new = step(there, away).and_then(|line| index.new.id(line));
                match (old, new) {
                    // The edge of both texts: every line there was is
                    // the same.
                    (None, None) => return (away > 1, if away > 1 { NEAR } else { 1 }),
                    _ if old == new => {}
                    _ => return (away > 1, away - 1),
                }
            }
            (true, NEAR)
        };
        let (line_above, above) = side(usize::checked_sub);
        let (line_below, below) = side(usize::checked_add);
        let whole = index.old.id(here).is_none_or(|id| {
            !index.texts[id as usize].cut
                || line_text(&self.old, here).trim() == line_text(&self.new, there).trim()
        });
        Agreement {
            sides: usize::from(line_above) + usize::from(line_below),
            whole,
            lines: above + below,
        }
    }

    fn index(&self) -> &Index {
        self.index
            .get_or_init(|| Index::new(&self.old, &self.new, self.top, self.bottom))
    }
}

/// The lines between those in common at the top and at the bottom, and
/// [`NEAR`] of those on either side, by their text.
struct Index {
    old: Numbered,
    new: Numbered,
    /// A line with the text of each number.
    texts: Vec<Named>,
    /// Whether an old line that is not indexed has the text of each number.
    outside: OnceCell<Vec<bool>>,
}

/// A line of one of the two texts.
struct Named {
    in_new: bool,
    line: u32,
    /// Whether its [snippet](snippet_of) was cut from a longer line.
    cut: bool,
}

impl Named {
    /// Its [snippet](snippet_of).
    fn text<'a>(&self, old: &'a TextStore, new: &'a TextStore) -> &'a str {
        let text = if self.in_new { new } else { old };
        snippet_of(line_text(text, self.line as usize)).0
    }
}

impl Index {
    fn new(old: &TextStore, new: &TextStore, top: usize, bottom: usize) -> Self {
        let mut ids = HashMap::new();
        let mut texts = Vec::new();
        let mut number = |text, in_new| {
            let count = TextStore::line_count(text);
            let between = top.min(count - bottom)..top.max(count - bottom);
            Numbered::new(text, in_new, &between, &mut ids, &mut texts)
        };
        let (old, new) = (number(old, false), number(new, true));
        Index {
            old,
            new,
            texts,
            outside: OnceCell::new(),
        }
    }

    fn outside(&self, old: &TextStore, new: &TextStore) -> &[bool] {
        self.outside.get_or_init(|| {
            let text_of = |named: &Named| named.text(old, new);
            let mut found: HashMap<&str, bool> = self
                .texts
                .iter()
                .map(|named| (text_of(named), false))
                .collect();
            let Range { start, end } = self.old.listed;
            for line in (0..start).chain(end..old.line_count()) {
                if let Some(found) = found.get_mut(snippet_of(line_text(old, line)).0) {
                    *found = true;
                }
            }
            let texts = self.texts.iter();
            texts.map(|named| found[text_of(named)]).collect()
        })
    }
}

/// Lines of one text, each with the number its text has in both.
struct Numbered {
    /// The line `ids` starts at.
    first: usize,
    ids: Vec<u32>,
    /// The lines whose places are listed; `ids` has [`NEAR`] more on
    /// either side, their neighbours.
    listed: Range<usize>,
    /// The places of each number, in order.
    places: Vec<Vec<u32>>,
}

impl Numbered {
    fn new<'a>(
        text: &'a TextStore,
        in_new: bool,
        between: &Range<usize>,
        numbers: &mut HashMap<(&'a str, bool), u32>,
        texts: &mut Vec<Named>,
    ) -> Self {
        let count = text.line_count();
        let wider = |by: usize| between.start.saturating_sub(by)..(between.end + by).min(count);
        let (listed, all) = (wider(NEAR), wider(2 * NEAR));
        let mut ids = Vec::with_capacity(all.len());
        let mut places: Vec<Vec<u32>> = vec![Vec::new(); texts.len()];
        let mut last = None;
        for line in all.clone() {
            let raw = line_text(text, line);
            let id = match last {
                Some((before, id)) if before == raw => id,
                _ => *numbers
                    .entry(snippet_of(raw))
                    .or_insert_with_key(|&(_, cut)| {
                        texts.push(Named {
                            in_new,
                            line: line as u32,
                            cut,
                        });
                        (texts.len() - 1) as u32
                    }),
            };
            last = Some((raw, id));
            ids.push(id);
            if listed.contains(&line) {
                let id = id as usize;
                if places.len() <= id {
                    places.resize(id + 1, Vec::new());
                }
                places[id].push(line as u32);
            }
        }
        Numbered {
            first: all.start,
            ids,
            listed,
            places,
        }
    }

    /// The number of the text of `line`; `None` past either end of the
    /// text.
    fn id(&self, line: usize) -> Option<u32> {
        self.ids.get(line.checked_sub(self.first)?).copied()
    }

    /// Where the text numbered `id` is, in order.
    fn places(&self, id: u32) -> &[u32] {
        self.places.get(id as usize).map_or(&[], Vec::as_slice)
    }
}

/// The [`OCCURRENCES`] of `places` nearest to `to`, nearest first.
fn nearest(places: &[u32], to: usize) -> impl Iterator<Item = usize> + '_ {
    let mut after = places.partition_point(|&place| (place as usize) < to);
    let mut before = after;
    std::iter::from_fn(move || {
        let below = places.get(after).map(|&place| place as usize);
        let above = before.checked_sub(1).map(|i| places[i] as usize);
        match (above, below) {
            (Some(above), below) if below.is_none_or(|below| to - above < below - to) => {
                before -= 1;
                Some(above)
            }
            (_, below) => {
                after += 1;
                below
            }
        }
    })
    .take(OCCURRENCES)
}

/// How many whole lines, line endings included, `old` and `new` have in
/// common at the top and at the bottom. A last line without an ending is
/// the same line at the top as one that has it.
fn common_lines(old: &TextStore, new: &TextStore) -> (usize, usize) {
    let (a, b) = (old.text(), new.text());
    if old.is_same(new) || a == b {
        return (old.line_count(), old.line_count());
    }
    let top = common_start(a.as_bytes(), b.as_bytes());
    let bottom = common_end(a.as_bytes(), b.as_bytes());
    // The lines that end within the bytes in common.
    let above = |text: &TextStore| line_at(text, floor_boundary(text.text(), top));
    // The lines that start within them. One that starts right where they
    // do counts when it does so in both texts.
    let starts_at = |text: &TextStore| {
        let from = text.text().len() - bottom;
        text.text().is_char_boundary(from) && line_start(text, line_at(text, from)) == from
    };
    let both = starts_at(old) && starts_at(new);
    let below = |text: &TextStore| {
        let from = floor_boundary(text.text(), text.text().len() - bottom);
        let line = line_at(text, from) + usize::from(!both);
        text.line_count().saturating_sub(line)
    };
    let lines = above(old).min(above(new));
    // Where one text ends, the line it ends with has no ending to compare.
    let one_ends = top == a.len().min(b.len());
    let line_ends = |text: &TextStore| {
        lines < text.line_count() && line_start(text, lines) + line_text(text, lines).len() == top
    };
    let last = one_ends && line_ends(old) && line_ends(new);
    (lines + usize::from(last), below(old).min(below(new)))
}

/// How many bytes `a` and `b` have in common from their start.
pub(crate) fn common_start(a: &[u8], b: &[u8]) -> usize {
    common(a, b, |text, range| &text[range])
}

/// How many bytes `a` and `b` have in common from their end.
pub(crate) fn common_end(a: &[u8], b: &[u8]) -> usize {
    common(a, b, |text, range| {
        &text[text.len() - range.end..text.len() - range.start]
    })
}

/// How many bytes `a` and `b` have in common from one end; `part` takes
/// a range counted from that end.
fn common(a: &[u8], b: &[u8], part: fn(&[u8], Range<usize>) -> &[u8]) -> usize {
    const CHUNK: usize = 4096;
    let shorter = a.len().min(b.len());
    let mut same = 0;
    for step in [CHUNK, 1] {
        while same + step <= shorter && part(a, same..same + step) == part(b, same..same + step) {
            same += step;
        }
    }
    same
}

/// The text of `line` without its ending; empty past the last line.
pub(crate) fn line_text(text: &TextStore, line: usize) -> &str {
    text.line_text(line + 1).unwrap_or("")
}

/// The line the byte at `offset` is on; one past the last line at the
/// end of a text that ends with a line ending.
pub(crate) fn line_at(text: &TextStore, offset: usize) -> usize {
    text.offset_to_pos(offset)
        .expect("offsets here are on character boundaries within the text")
        .line
        - 1
}

/// The offset `line` starts at.
pub(crate) fn line_start(text: &TextStore, line: usize) -> usize {
    text.pos_to_offset(&PosSpec::at_line_col(line + 1, 1))
        .expect("lines here are within the text")
}
