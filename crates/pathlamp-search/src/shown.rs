//! Looking only for what is shown: the match a step reaches and the
//! matches in the bytes on the screen, without the full list, and able to
//! be stopped. Each answers as the list [`Matcher::find`] gives would.
//!
//! `keep_going` is asked while the text is searched: between matches, and
//! between pieces of whole lines where the pattern stays within its line.
//! Once it says false the answer is [`Stopped`], and it is not asked again.

use pathlamp_text::{Range, TextStore};

use crate::{Direction, Matcher};

/// Of bytes, or of lines.
type Span = std::ops::Range<usize>;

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

impl Matcher {
    /// The match that [`first_from`](crate::first_from) picks from the
    /// full list: forward the first one starting at or after `origin`,
    /// backward the last one starting before it. `None` without a match.
    pub fn first(
        &self,
        _text: &TextStore,
        _origin: usize,
        _direction: Direction,
        _keep_going: impl FnMut() -> bool,
    ) -> Result<Option<Reached>, Stopped> {
        todo!("search-matching-linear")
    }

    /// The match that [`step`](crate::step) picks from the full list:
    /// `count` matches on from `origin`, where one that starts at
    /// `origin` does not count. A `count` of 0 is 1. `None` without a
    /// match.
    pub fn step(
        &self,
        _text: &TextStore,
        _origin: usize,
        _direction: Direction,
        _count: usize,
        _keep_going: impl FnMut() -> bool,
    ) -> Result<Option<Reached>, Stopped> {
        todo!("search-matching-linear")
    }

    /// The matches that [`overlapping`](crate::overlapping) picks from
    /// the full list for the byte range `start..end`, in order. One that
    /// only touches an end of the range, ending at `start` or starting at
    /// `end`, has no byte in it and is not one of them.
    pub fn overlapping(
        &self,
        _text: &TextStore,
        _start: usize,
        _end: usize,
        _keep_going: impl FnMut() -> bool,
    ) -> Result<Vec<Range>, Stopped> {
        todo!("search-matching-linear")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
