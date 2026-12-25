//! Looking only for what is shown: the match a step reaches and the
//! matches in the bytes on the screen, without the full list, and able to
//! be stopped. Each answers as the list [`Matcher::find`] gives would.
//!
//! `keep_going` is asked while the text is searched: between matches, and
//! between pieces of whole lines where the pattern stays within its line.
//! Once it says false the answer is [`Stopped`], and it is not asked again.

use std::collections::VecDeque;

use pathlamp_text::{Range, TextStore};
use regex::Regex;

use crate::session::has_to_do;
use crate::{Direction, Matcher, with_positions};

/// Of bytes, or of lines.
pub(crate) type Span = std::ops::Range<usize>;

/// The search was told to stop before it knew the answer. It says nothing
/// about what matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped;

/// A match reached from a byte offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reached {
    pub range: Range,
    /// Reaching it went past the end (backward: the start) of the text
    /// and on from the other end.
    pub wrapped: bool,
}

/// The most bytes of a piece of several lines: little enough to be done
/// with in a moment, and enough that the pieces cost little beside the
/// matching. A longer line is a piece of its own.
const PIECE: usize = 16 * 1024;

/// The lines to look in first of `lines`, some of `text` counted from 0,
/// on the way in `direction`: as many whole ones as a [`PIECE`] has room
/// for, at least one.
fn next_piece(text: &TextStore, lines: &Span, direction: Direction) -> Span {
    let starts = text.line_starts();
    let bytes = bytes_of(text, lines);
    if bytes.len() <= PIECE {
        return lines.clone();
    }
    match direction {
        Direction::Forward => {
            let ends = starts.partition_point(|&start| start <= bytes.start + PIECE) - 1;
            lines.start..ends.max(lines.start + 1)
        }
        Direction::Backward => {
            let first = starts.partition_point(|&start| start < bytes.end - PIECE);
            first.min(lines.end - 1)..lines.end
        }
    }
}

/// The bytes of `lines` of `text`, counted from 0, with their line ends.
fn bytes_of(text: &TextStore, lines: &Span) -> Span {
    let start = |line: usize| text.line_starts().get(line).copied();
    let len = text.text().len();
    start(lines.start).unwrap_or(len)..start(lines.end).unwrap_or(len)
}

/// The matches in `bytes` of `text`, whole lines, in order: those with a
/// character in them, and those of no character that are an empty line.
/// `keep_going` is asked before each run of the engine; after [`Stopped`]
/// there is no more to ask for.
///
/// The engine is run from place to place here, since the `find_iter` of a
/// [`Regex`] gives no match of no character where the one before it ends.
pub(crate) fn matches(
    regex: &Regex,
    text: &TextStore,
    bytes: Span,
    keep_going: &mut impl FnMut() -> bool,
) -> impl Iterator<Item = Result<Span, Stopped>> {
    let lines = &text.text()[bytes.clone()];
    let mut from = 0;
    std::iter::from_fn(move || {
        while from <= lines.len() {
            if !keep_going() {
                return Some(Err(Stopped));
            }
            let found = regex.find_at(lines, from)?;
            from = found.end();
            if found.is_empty() {
                from += lines[from..].chars().next().map_or(1, char::len_utf8);
            }
            if !found.is_empty() || is_empty_line(lines, found.start()) {
                return Some(Ok(bytes.start + found.start()..bytes.start + found.end()));
            }
        }
        None
    })
}

/// Whether an empty line starts at the byte offset `at` of `lines`, which
/// are whole: a line end is there, and before it another or nothing. Not so
/// between a CR and its LF, nor after the last line end.
fn is_empty_line(lines: &str, at: usize) -> bool {
    let bytes = lines.as_bytes();
    let before = at.checked_sub(1).map(|before| bytes[before]);
    match bytes.get(at) {
        Some(b'\n') => matches!(before, None | Some(b'\n')),
        Some(b'\r') => matches!(before, None | Some(b'\n' | b'\r')),
        _ => false,
    }
}

impl Matcher {
    /// The match that [`first_from`](crate::first_from) picks from the
    /// full list: forward the first one starting at or after `origin`,
    /// backward the last one starting before it. `None` without a match.
    pub fn first(
        &self,
        text: &TextStore,
        origin: usize,
        direction: Direction,
        keep_going: impl FnMut() -> bool,
    ) -> Result<Option<Reached>, Stopped> {
        self.nearest(text, origin, direction, 1, keep_going)
    }

    /// The match that [`step`](crate::step) picks from the full list:
    /// `count` matches on from `origin`, where one that starts at
    /// `origin` does not count. A `count` of 0 is 1. `None` without a
    /// match.
    pub fn step(
        &self,
        text: &TextStore,
        origin: usize,
        direction: Direction,
        count: usize,
        keep_going: impl FnMut() -> bool,
    ) -> Result<Option<Reached>, Stopped> {
        let split = match direction {
            Direction::Forward => origin.saturating_add(1),
            Direction::Backward => origin,
        };
        self.nearest(text, split, direction, count, keep_going)
    }

    /// The matches that [`overlapping`](crate::overlapping) picks from
    /// the full list for the byte range `start..end`, in order. One that
    /// only touches an end of the range, ending at `start` or starting at
    /// `end`, has no byte in it and is not one of them; one of no character
    /// is, when it is at `start`.
    pub fn overlapping(
        &self,
        text: &TextStore,
        start: usize,
        end: usize,
        keep_going: impl FnMut() -> bool,
    ) -> Result<Vec<Range>, Stopped> {
        self.overlapping_any(text, std::slice::from_ref(&(start..end)), keep_going)
    }

    /// The matches that have to do with one of the byte ranges `ranges`, as
    /// [`overlapping`](Matcher::overlapping) has it for one, in order and
    /// each once. The ranges are in order and share no byte. A line is gone
    /// through once for all the ranges in it.
    pub fn overlapping_any(
        &self,
        text: &TextStore,
        ranges: &[Span],
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<Vec<Range>, Stopped> {
        let Some(regex) = &self.regex else {
            return Ok(Vec::new());
        };
        let mut shown = Vec::new();
        // An empty range at the start of a line is in that line.
        let with_a_byte = |range: &Span| range.start..range.end.max(range.start.saturating_add(1));
        let line_in_common = |a: &Span, b: &Span| {
            self.lines_with(text, b).start < self.lines_with(text, &with_a_byte(a)).end
        };
        for together in ranges.chunk_by(line_in_common) {
            // The ranges that end after the last match.
            let mut left = together;
            let wanted = together[0].start..with_a_byte(&together[together.len() - 1]).end;
            for piece in self.pieces(text, &wanted, Direction::Forward) {
                for found in matches(regex, text, piece, &mut keep_going) {
                    let found = found?;
                    let is_past =
                        |range: &Span| range.end <= found.start && !has_to_do(&found, range);
                    left = &left[left.partition_point(is_past)..];
                    let Some(next) = left.first() else {
                        break;
                    };
                    if has_to_do(&found, next) {
                        shown.push(found);
                    }
                }
            }
        }
        Ok(with_positions(text, shown))
    }

    /// The first match that starts in the byte range `range`; `None` without
    /// one. No match that starts after the range is gone past.
    pub fn first_starting_in(
        &self,
        text: &TextStore,
        range: Span,
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<Option<Range>, Stopped> {
        let Some(regex) = &self.regex else {
            return Ok(None);
        };
        for piece in self.pieces(text, &range, Direction::Forward) {
            for found in matches(regex, text, piece, &mut keep_going) {
                let found = found?;
                if found.start >= range.end {
                    return Ok(None);
                }
                if found.start >= range.start {
                    return Ok(with_positions(text, [found]).pop());
                }
            }
        }
        Ok(None)
    }

    /// The match number `count` on the way in `direction` from the byte
    /// offset `split`: forward the ones starting at or after it come
    /// first, backward the ones starting before it, and then the others.
    fn nearest(
        &self,
        text: &TextStore,
        split: usize,
        direction: Direction,
        count: usize,
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<Option<Reached>, Stopped> {
        let Some(regex) = &self.regex else {
            return Ok(None);
        };
        let (before, after) = (0..split, split..usize::MAX);
        let sides = match direction {
            Direction::Forward => [after, before],
            Direction::Backward => [before, after],
        };
        let mut left = count.max(1);
        let mut wrapped = false;
        let reached = |found: Span, wrapped| {
            let range = with_positions(text, [found]).pop();
            Ok(range.map(|range| Reached { range, wrapped }))
        };
        loop {
            let wanted = left;
            // The bytes looked through, and whether a match was met there,
            // on either side.
            let (mut looked, mut met) = (0, false);
            for side in &sides {
                for piece in self.pieces(text, side, direction) {
                    looked += piece.len();
                    // Backward, the last matches of the piece, no more of
                    // them than are left to go.
                    let mut last = VecDeque::new();
                    for found in matches(regex, text, piece, &mut keep_going) {
                        let found = found?;
                        met = true;
                        if found.start >= side.end {
                            break;
                        }
                        if found.start < side.start {
                            continue;
                        }
                        match direction {
                            Direction::Forward if left == 1 => return reached(found, wrapped),
                            Direction::Forward => left -= 1,
                            Direction::Backward => {
                                last.push_back(found);
                                if last.len() > left {
                                    last.pop_front();
                                }
                            }
                        }
                    }
                    if last.len() == left {
                        return reached(last[0].clone(), wrapped);
                    }
                    left -= last.len();
                }
                if !met && looked == text.text().len() {
                    return Ok(None);
                }
                wrapped = true;
            }
            // Once around: `count` may be any number of times that.
            let all = wanted - left;
            if all == 0 {
                return Ok(None);
            }
            left = (left - 1) % all + 1;
        }
    }

    /// The lines, counted from 0, to look through for the matches that have
    /// to do with the bytes `wanted`: those these are in, or all when a
    /// match may span lines.
    fn lines_with(&self, text: &TextStore, wanted: &Span) -> Span {
        let starts = text.line_starts();
        if self.line_bound {
            let first = starts.partition_point(|&start| start <= wanted.start) - 1;
            first..starts.partition_point(|&start| start < wanted.end)
        } else {
            0..starts.len()
        }
    }

    /// The bytes to look through, piece by piece on the way in
    /// `direction`, for the matches that have to do with the bytes
    /// `wanted`: those of the [`lines_with`](Matcher::lines_with) them, all
    /// at once when a match may span lines.
    fn pieces(
        &self,
        text: &TextStore,
        wanted: &Span,
        direction: Direction,
    ) -> impl Iterator<Item = Span> {
        let mut lines = self.lines_with(text, wanted);
        std::iter::from_fn(move || {
            if lines.is_empty() {
                return None;
            }
            let piece = if self.line_bound {
                next_piece(text, &lines, direction)
            } else {
                lines.clone()
            };
            match direction {
                Direction::Forward => lines.start = piece.end,
                Direction::Backward => lines.end = piece.start,
            }
            Some(bytes_of(text, &piece))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What [`matches`] gives in all of `source`, and how often it asked
    /// whether to go on.
    fn runs(pattern: &str, source: &str) -> (Vec<Span>, usize) {
        let text = TextStore::from_bytes(source.as_bytes());
        let regex = regex::RegexBuilder::new(pattern)
            .multi_line(true)
            .crlf(true)
            .build()
            .unwrap();
        let mut asked = 0;
        let mut keep_going = || {
            asked += 1;
            true
        };
        let found = matches(&regex, &text, 0..source.len(), &mut keep_going)
            .map(Result::unwrap)
            .collect();
        (found, asked)
    }

    /// The engine's own iterator gives none there.
    #[test]
    fn an_empty_line_counts_where_the_match_before_it_ends() {
        for (source, wanted) in [
            ("a\n\nb", vec![0..2, 2..2]),
            ("a\n\n\n", vec![0..2, 2..2, 3..3]),
            ("a\nb\n\n", vec![0..2, 4..4]),
            ("a\n", vec![0..2]),
        ] {
            assert_eq!(runs(r"a\n|^$", source).0, wanted, "{source:?}");
        }
    }

    /// It asks before each run of the engine, of which there is one for
    /// each place, also for one that does not count.
    #[test]
    fn a_match_of_no_character_is_looked_for_once_at_each_place() {
        let (found, asked) = runs("x*", "aéx\n\nb");
        assert_eq!(found, [3..4, 5..5]);
        assert_eq!(asked, 7);
    }

    /// The two sides of the origin are then in the same piece.
    #[test]
    fn a_text_that_is_one_piece_without_a_match_is_looked_through_once() {
        let text = TextStore::from_bytes("x".repeat(100).as_bytes());
        for pattern in ["zzz", "zz\nz"] {
            let matcher = Matcher::new(&crate::Query {
                pattern: pattern.into(),
                ..crate::Query::default()
            })
            .unwrap();
            for direction in [Direction::Forward, Direction::Backward] {
                let mut asked = 0;
                let answer = matcher.step(&text, 50, direction, 1, || {
                    asked += 1;
                    true
                });
                assert_eq!((answer, asked), (Ok(None), 1), "{pattern:?} {direction:?}");
            }
        }
    }

    /// Empty ranges too, and each match once, whichever ranges share its
    /// line.
    #[test]
    fn ranges_have_the_empty_places_in_them_once() {
        let text = TextStore::from_bytes(b"foo\n\n\nbar\n");
        let query = crate::Query {
            pattern: "^$".into(),
            mode: crate::Mode::Regex,
            ..crate::Query::default()
        };
        let matcher = Matcher::new(&query).unwrap();
        let cases = [
            (vec![(4, 4)], vec![4]),
            (vec![(4, 4), (4, 5)], vec![4]),
            (vec![(0, 4), (4, 4), (4, 4)], vec![4]),
            (vec![(4, 4), (5, 5)], vec![4, 5]),
            (vec![(0, 4), (6, 9)], vec![]),
            (vec![(3, 5), (5, 6)], vec![4, 5]),
        ];
        for (ranges, wanted) in cases {
            let ranges: Vec<Span> = ranges.iter().map(|&(start, end)| start..end).collect();
            let found = matcher.overlapping_any(&text, &ranges, || true).unwrap();
            let places: Vec<usize> = found.iter().map(|r| r.start.offset).collect();
            assert_eq!(places, wanted, "{ranges:?}");
        }
    }

    /// The pieces of all the lines of `text` in `direction`, as bytes.
    fn pieces(text: &TextStore, direction: Direction) -> Vec<Span> {
        let mut lines = 0..text.line_starts().len();
        let mut pieces = Vec::new();
        while !lines.is_empty() {
            let piece = next_piece(text, &lines, direction);
            assert!(!piece.is_empty());
            pieces.push(bytes_of(text, &piece));
            match direction {
                Direction::Forward => lines.start = piece.end,
                Direction::Backward => lines.end = piece.start,
            }
        }
        pieces
    }

    #[test]
    fn a_piece_has_the_lines_there_is_room_for() {
        let line = |len: usize| format!("{}\n", "x".repeat(len - 1));
        for (lens, forward, backward) in [
            // Just as many as there is room for, and one byte more: the
            // last line has no line end.
            (vec![PIECE / 2, PIECE / 2 + 1], vec![2], vec![2]),
            (vec![PIECE / 2, PIECE / 2 + 2], vec![1, 1], vec![1, 1]),
            // A long line, alone wherever it is.
            (vec![5, 3 * PIECE, 5, 5], vec![1, 1, 2], vec![2, 1, 1]),
            (vec![3 * PIECE, 5], vec![1, 1], vec![1, 1]),
            (vec![PIECE - 5, 5, 5], vec![2, 1], vec![2, 1]),
            (vec![5], vec![1], vec![1]),
        ] {
            let mut source: String = lens.iter().map(|&len| line(len)).collect();
            source.pop();
            let text = TextStore::from_bytes(source.as_bytes());
            for (direction, counts) in [
                (Direction::Forward, forward),
                (Direction::Backward, backward),
            ] {
                let mut found = pieces(&text, direction);
                let lines: Vec<usize> = found
                    .iter()
                    .map(|piece| source[piece.clone()].split_inclusive('\n').count())
                    .collect();
                assert_eq!(lines, counts, "{direction:?} {lens:?}");
                if direction == Direction::Backward {
                    found.reverse();
                }
                let joined: String = found.into_iter().map(|piece| &source[piece]).collect();
                assert!(joined == source, "{direction:?} {lens:?}");
            }
        }
    }
}
