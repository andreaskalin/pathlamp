//! Looking only for what is shown: the match a step reaches and the
//! matches in the bytes on the screen, without the full list, and able to
//! be stopped. Each answers as the list [`Matcher::find`] gives would.
//!
//! `keep_going` is asked while the text is searched: between matches, and
//! between pieces of whole lines where the pattern stays within its line.
//! Once it says false the answer is [`Stopped`], and it is not asked again.

use pathlamp_text::{Range, TextStore};

use crate::{Direction, Matcher};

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
