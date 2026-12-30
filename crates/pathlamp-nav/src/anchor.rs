//! Keeping the place across a reload: finding a position of an old
//! revision of a document again in the new one.
//!
//! Four stages, in order:
//!
//! 1. **Exact**: the offset itself, when the [`CONTEXT`] bytes before
//!    and after it are the same in both texts, and stage 2 does not find
//!    the line somewhere else with a neighbour beside it, or changed
//!    somewhere else while the line here is another old one. (In text that
//!    repeats itself the same bytes can be another record's.)
//!    Nor when that text is elsewhere in the line, moved by a change
//!    before it.
//! 2. **Snippet**: the line itself, found by its text, the anchor's
//!    [snippet](Anchor::snippet), as a whole line without the whitespace
//!    around it (a snippet cut from a longer line: as the start of one).
//!    A blank line is a line like any other. When nothing above it
//!    changed it keeps its number, and when nothing below it changed it
//!    moves with the end of the text (with several changes not so close
//!    to one of them; the `lines` module has the details). Otherwise, of
//!    several lines with that text the one whose neighbours above and
//!    below agree best with the old ones is taken, and of equally good
//!    ones the one nearest to the old place moved by what was inserted or
//!    removed above it. One that agrees better with another old line is
//!    that line's own. With no neighbour in common, only a text that each
//!    revision has once is found. A blank line that is not found goes to
//!    the nearest line above it that has text.
//!
//!    A line that is not found by its text may have changed. It is looked
//!    for in a few places only: on the line with its number, and where the
//!    nearest lines above and below it that were certainly kept say it is
//!    (`in_its_place` in the `lines` module), since lines may have been added or
//!    removed above it too. Of those that are the **same line, changed**,
//!    the one with the most in common with it is taken, and of equally good
//!    ones the one between the kept lines. Two lines have in common what they
//!    start with, what they end with and the runs of text between (the
//!    `runs` module). Records that merely look alike have much of that
//!    too, but the line shares it with the lines beside it as well. So
//!    what the new line has in common with a neighbour of the old one does
//!    not count, and of the rest of the shorter line at least half, or
//!    [`CONTEXT`] bytes, must be the old line's. (Of the shorter one, so
//!    that a line may grow or shrink to many times its length, as one-line
//!    JSON does.) Nor may the old text have had the new line already. The
//!    rule leans towards the same line: a wrong `text` costs less than a
//!    place lost.
//!
//!    Within the line the place is told by what the two have in common: in
//!    text that is still there it moves with that text, also between two
//!    changes, and in a change it goes to the start of that change, right
//!    after the nearest text before it that is still there. The character
//!    is then [gone](ReAnchor::character).
//! 3. **Heading**: the start of the heading with the anchor's slug, when
//!    the new text still has one.
//! 4. **Line**: the start of the old line number, or of the last line
//!    when the new text is shorter.
//!
//! Plain data in, plain data out: texts, offsets and heading slugs. The
//! caller supplies the headings, so this is the same for every kind of
//! document; a document without headings skips stage 3.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::rc::Rc;

use pathlamp_model::{Anchor, Location, View};
use pathlamp_text::TextStore;

use crate::lines::{Found, Lines, common_end, common_start, line_at, line_start, line_text};
use crate::runs::Runs;

/// How many bytes on either side of an offset stage 1 compares.
pub const CONTEXT: usize = 64;

/// The most bytes a snippet keeps.
pub const SNIPPET_MAX: usize = 120;

/// A heading as re-anchoring sees it: its slug and the byte offset it
/// starts at. The caller supplies them in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub slug: String,
    pub offset: usize,
}

/// Which stage found the place again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Exact,
    Snippet,
    Heading,
    Line,
}

impl Stage {
    /// The word the status line, the configuration docs and the
    /// `doc.reload` result use for the stage.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Exact => "exact",
            Stage::Snippet => "text",
            Stage::Heading => "heading",
            Stage::Line => "line",
        }
    }
}

/// The anchor of `offset` in `old`: the text of its line, trimmed and
/// cut to at most [`SNIPPET_MAX`] bytes on a character boundary (an
/// empty line takes the nearest non-empty line above, else the empty
/// snippet), and the slug of the last heading at or before it.
pub fn anchor_of(old: &TextStore, headings: &[Heading], offset: usize) -> Anchor {
    let offset = floor_boundary(old.text(), offset);
    Anchor {
        heading_slug: heading_at(headings, offset).map(|h| h.slug.clone()),
        snippet: line_with_text(old, line_at(old, offset))
            .map(|line| snippet_of(line_text(old, line)).0.to_owned())
            .unwrap_or_default(),
    }
}

/// Finds places of one revision of a document again in the next. What
/// the two texts have in common is worked out once and shared by all the
/// places: a reload asks for the location, every history entry and every
/// mark, each with the top line of its view.
pub struct ReAnchor<'a> {
    old: &'a TextStore,
    new: &'a TextStore,
    old_headings: &'a [Heading],
    new_headings: &'a [Heading],
    lines: Lines,
    /// What the pairs of an old and a new line asked for so far have in
    /// common: a long line is compared once, not for each place in it.
    common: RefCell<HashMap<(usize, usize), Rc<Common>>>,
}

/// What an old and a new line, without the whitespace around them, have in
/// common: `start` bytes from their start, past those `end` bytes from
/// their end, and `runs` between the two, counted from where that part starts.
/// The start and the end are on character boundaries.
#[derive(Debug)]
struct Common {
    start: usize,
    end: usize,
    runs: Runs,
}

impl Common {
    fn of(old: &str, new: &str) -> Common {
        let start = floor_boundary(old, common_start(old.as_bytes(), new.as_bytes()));
        let mut end = common_end(&old.as_bytes()[start..], &new.as_bytes()[start..]);
        while !old.is_char_boundary(old.len() - end) {
            end -= 1;
        }
        let between = |text: &str| start..text.len() - end;
        let runs = Runs::of(&old.as_bytes()[between(old)], &new.as_bytes()[between(new)]);
        Common { start, end, runs }
    }

    /// How many bytes that is.
    fn len(&self) -> usize {
        self.start + self.end + self.runs.len()
    }

    /// Where the byte at `at` of the `old` line is in the `new` one, and
    /// whether it is there; else that is the start of the change it is in.
    fn place(&self, at: usize, old: &str, new: &str) -> (usize, bool) {
        let from_end = old.len() - at;
        if from_end <= self.end {
            return (new.len() - from_end, true);
        }
        if at < self.start {
            return (at, true);
        }
        let (place, kept) = self.runs.place(at - self.start);
        (floor_boundary(new, self.start + place), kept)
    }
}

/// Where a place is in the new text.
#[derive(Debug, Clone, Copy)]
struct Again {
    offset: usize,
    stage: Stage,
    /// Whether the character at the place is there; else the place is the
    /// nearest to it that was found.
    kept: bool,
}

impl<'a> ReAnchor<'a> {
    pub fn new(
        old: &'a TextStore,
        new: &'a TextStore,
        old_headings: &'a [Heading],
        new_headings: &'a [Heading],
    ) -> Self {
        ReAnchor::with(None, old, new, old_headings, new_headings)
    }

    /// [`new`](Self::new) with the lines `compared` before, when that was
    /// done with these very texts.
    pub fn with(
        compared: Option<Lines>,
        old: &'a TextStore,
        new: &'a TextStore,
        old_headings: &'a [Heading],
        new_headings: &'a [Heading],
    ) -> Self {
        let compared = compared.filter(|lines| lines.are_of(old, new));
        ReAnchor {
            old,
            new,
            old_headings,
            new_headings,
            lines: compared.unwrap_or_else(|| Lines::new(old, new)),
            common: RefCell::default(),
        }
    }

    /// Where `offset` of the old text is in the new one, and the stage
    /// that found it. The result is always a valid position there.
    pub fn place(&self, offset: usize) -> (usize, Stage) {
        let again = self.again(offset);
        (again.offset, again.stage)
    }

    /// Where the character at `offset` of the old text is in the new one:
    /// its [place](Self::place), or `None` when that is only the nearest
    /// there is to a character that is gone.
    pub fn character(&self, offset: usize) -> Option<usize> {
        let again = self.again(offset);
        again.kept.then_some(again.offset)
    }

    fn again(&self, offset: usize) -> Again {
        let offset = floor_boundary(self.old.text(), offset);
        let line = line_at(self.old, offset);
        let itself = self.lines.find(line);
        if exact(self.old.text(), self.new.text(), offset) {
            let here = line_at(self.new, offset);
            let there = itself.map(|found| found.line);
            let there = there.or_else(|| self.changed(line));
            // The same bytes can be another line's: this one is beside its
            // neighbour elsewhere, or changed elsewhere and an old line here.
            let elsewhere = there.is_some_and(|there| there != here)
                && itself.map_or_else(|| !self.lines.is_new(here), |found| found.beside);
            // The same bytes can be another part of the line, moved here by
            // a change before them.
            let moved = there == Some(here) && {
                let (found, kept) = self.in_line(offset, line, here);
                kept && found != offset
            };
            if !elsewhere && !moved {
                return Again {
                    offset,
                    stage: Stage::Exact,
                    kept: true,
                };
            }
        }
        if let Some((offset, kept)) = self.by_line(offset, line, itself) {
            return Again {
                offset,
                stage: Stage::Snippet,
                kept,
            };
        }
        let line = line.min(self.new.line_count() - 1);
        let (offset, stage) = match self.by_heading(offset) {
            Some(found) => (found, Stage::Heading),
            None => (line_start(self.new, line), Stage::Line),
        };
        Again {
            offset,
            stage,
            kept: false,
        }
    }

    /// `location`, a place in the old text, in the new one: its `pos`,
    /// and its view's top line by finding the start of that line the same
    /// way, so the screen stays on the same section. The horizontal
    /// scroll is kept; `anchor` is the one the place was found by. The
    /// stage is that of `pos`, the place the reader follows; the top
    /// line's is not reported.
    pub fn location(&self, location: &Location) -> (Location, Stage) {
        let (found, stage) = self.place(location.pos.offset);
        let view = location.view.map(|view| {
            let line = view.top_line.clamp(1, self.old.line_count());
            let (found, _) = self.place(line_start(self.old, line - 1));
            View {
                top_line: pos_at(self.new, found).line,
                ..view
            }
        });
        let located = Location {
            path: location.path.clone(),
            pos: pos_at(self.new, found),
            anchor: Some(anchor_of(self.old, self.old_headings, location.pos.offset)),
            view,
        };
        (located, stage)
    }

    /// Stage 2: the line `offset` is on, found as `itself`, or the nearest
    /// one above it that has text when that is a blank one that is gone.
    /// Also whether the character at `offset` is there.
    fn by_line(&self, offset: usize, line: usize, itself: Option<Found>) -> Option<(usize, bool)> {
        if let Some(found) = itself {
            return Some(self.in_line(offset, line, found.line));
        }
        let text = line_with_text(self.old, line)?;
        if text == line {
            let there = self.changed(line)?;
            return Some(self.in_line(offset, line, there));
        }
        let found = self.lines.find(text)?;
        let (place, _) = self.in_line(offset, text, found.line);
        Some((place, false))
    }

    /// Where `line`, which was not found by its text, is changed: of the
    /// lines [in its place](Lines::in_its_place) that are the [same
    /// line](Self::same_line), the one with the most in common with it.
    fn changed(&self, line: usize) -> Option<usize> {
        let mut places = self.lines.in_its_place(line);
        // Stable: of equally good ones the first stays first.
        places.sort_by_key(|&there| Reverse(self.common(line, there).len()));
        places
            .into_iter()
            .find(|&there| self.same_line(line, there))
    }

    /// Whether the new line `there` is `line`, changed: it has enough in
    /// common with it that it does not have in common with the lines beside
    /// `line` too.
    fn same_line(&self, line: usize, there: usize) -> bool {
        let (old, new) = self.texts(line, there);
        let shorter = old.len().min(new.len());
        let common = self.common(line, there).len();
        let enough = |alike: usize| {
            let own = common.saturating_sub(alike);
            own > 0 && (2 * own >= shorter.saturating_sub(alike) || own >= CONTEXT)
        };
        // What is too little by itself is so without a part of it too: the
        // lines beside it need not be compared.
        if !enough(0) {
            return false;
        }
        let beside = [line.checked_sub(1), Some(line + 1)];
        let alike = beside
            .into_iter()
            .flatten()
            .filter(|&line| line < self.old.line_count())
            .map(|line| self.common(line, there).len())
            .max();
        enough(alike.unwrap_or(0))
    }

    /// The texts of the old `line` and the new one `there`, without the
    /// whitespace around them.
    fn texts(&self, line: usize, there: usize) -> (&'a str, &'a str) {
        let (old, new) = (line_text(self.old, line), line_text(self.new, there));
        (old.trim(), new.trim())
    }

    fn common(&self, line: usize, there: usize) -> Rc<Common> {
        let mut known = self.common.borrow_mut();
        let common = known.entry((line, there)).or_insert_with(|| {
            let (old, new) = self.texts(line, there);
            Rc::new(Common::of(old, new))
        });
        Rc::clone(common)
    }

    /// The place in line `there` of the new text that `offset`, on `line`
    /// of the old one or on a blank one below it, has there, and whether its
    /// character is there. In the text of the line it is told by what the
    /// two lines have [in common](Common).
    /// Outside it (the line's leading whitespace, the whitespace after it or
    /// the empty lines below it) it keeps its distance from the text as long
    /// as what is between the two is found beside the new text too, and else
    /// is clamped to it. On a blank line it keeps its distance from the
    /// line's start, as far as the new one goes.
    fn in_line(&self, offset: usize, line: usize, there: usize) -> (usize, bool) {
        let (raw, new_raw) = (line_text(self.old, line), line_text(self.new, there));
        let (from, to) = (line_start(self.old, line), line_start(self.new, there));
        let (text, new_text) = self.texts(line, there);
        if text.is_empty() {
            let within = floor_boundary(new_raw, offset - from);
            return (to + within, within == offset - from);
        }
        let start = from + lead(raw);
        let found = to + lead(new_raw);
        let (end, past) = (start + text.len(), found + new_text.len());
        let (old, new) = (self.old.text(), self.new.text());
        if offset < start {
            let between = &old[offset..start];
            match found.checked_sub(between.len()) {
                Some(place) if new.get(place..found) == Some(between) => (place, true),
                _ => (found, false),
            }
        } else if offset > end {
            let between = &old[end..offset];
            match new.get(past..past + between.len()) {
                Some(same) if same == between => (past + between.len(), true),
                _ => (past, false),
            }
        } else {
            let common = self.common(line, there);
            let (place, kept) = common.place(offset - start, text, new_text);
            (found + place, kept)
        }
    }

    /// Stage 3: the heading `offset` is under, by its slug.
    fn by_heading(&self, offset: usize) -> Option<usize> {
        let slug = &heading_at(self.old_headings, offset)?.slug;
        let heading = self.new_headings.iter().find(|h| h.slug == *slug)?;
        let start = heading.offset;
        self.new.text().is_char_boundary(start).then_some(start)
    }
}

/// [`ReAnchor::place`] for a single place.
pub fn re_anchor(
    old: &TextStore,
    new: &TextStore,
    old_headings: &[Heading],
    new_headings: &[Heading],
    offset: usize,
) -> (usize, Stage) {
    ReAnchor::new(old, new, old_headings, new_headings).place(offset)
}

/// [`ReAnchor::location`] for a single location.
pub fn re_anchor_location(
    old: &TextStore,
    new: &TextStore,
    old_headings: &[Heading],
    new_headings: &[Heading],
    location: &Location,
) -> (Location, Stage) {
    ReAnchor::new(old, new, old_headings, new_headings).location(location)
}

/// The last heading at or before `offset`.
fn heading_at(headings: &[Heading], offset: usize) -> Option<&Heading> {
    headings.iter().take_while(|h| h.offset <= offset).last()
}

/// Stage 1: the bytes up to [`CONTEXT`] before and after `offset` are
/// equal in both texts (fewer at either end, the same number in both).
fn exact(old: &str, new: &str, offset: usize) -> bool {
    if offset > new.len() || !new.is_char_boundary(offset) {
        return false;
    }
    let (old, new) = (old.as_bytes(), new.as_bytes());
    let before = offset.saturating_sub(CONTEXT)..offset;
    old[before.clone()] == new[before] && after(old, offset) == after(new, offset)
}

/// The bytes up to [`CONTEXT`] after `offset`.
fn after(text: &[u8], offset: usize) -> &[u8] {
    &text[offset..(offset + CONTEXT).min(text.len())]
}

/// How many bytes of whitespace `line` starts with.
fn lead(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// `line`, or the nearest one above it that has text; `None` when there
/// is none.
fn line_with_text(text: &TextStore, line: usize) -> Option<usize> {
    (0..=line)
        .rev()
        .find(|&line| !line_text(text, line).trim().is_empty())
}

/// The snippet of a line: its text without the whitespace around it, cut
/// to at most [`SNIPPET_MAX`] bytes; and whether it was cut.
pub(crate) fn snippet_of(line: &str) -> (&str, bool) {
    let trimmed = line.trim();
    let cut = floor_boundary(trimmed, SNIPPET_MAX);
    (trimmed[..cut].trim_end(), cut < trimmed.len())
}

fn pos_at(text: &TextStore, offset: usize) -> pathlamp_text::Pos {
    text.offset_to_pos(offset)
        .expect("offsets here are on character boundaries within the text")
}

/// `offset`, at most the length of `text`, moved back to a character
/// boundary.
pub(crate) fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(old: &str, new: &str, offset: usize) -> (usize, Stage) {
        let store = |text: &str| TextStore::from_bytes(text.as_bytes());
        re_anchor(&store(old), &store(new), &[], &[], offset)
    }

    #[test]
    fn a_place_within_the_ending_of_a_blank_line_stays_in_the_same_text() {
        let text = "one\r\n\r\ntwo\r\n";
        assert_eq!(moved(text, text, 6), (6, Stage::Exact));
    }

    #[test]
    fn of_two_lines_as_alike_the_one_between_the_kept_neighbours_is_the_changed_one() {
        let old = "a kept line\nremoved\nremoved too\ncall the plumber about the tap\nlast\n";
        let new = "a kept line\ncall the plumber about the sink\nlast\n\
                   call the plumber about the door\nmore\n";
        let plumber = |text: &str| text.find("plumber").unwrap();
        assert_eq!(
            moved(old, new, plumber(old)),
            (plumber(new), Stage::Snippet)
        );
    }

    /// The records are as long as each other, so the bytes around the place
    /// are those of the record before it at the old offset.
    #[test]
    fn the_same_bytes_in_another_old_line_are_not_the_place_in_a_changed_line() {
        let record = |id: usize, state: &str| {
            let text = "words that every record has, ".repeat(8);
            format!("{{\"id\":{id},\"state\":\"{state}\",\"text\":\"{text}\"}}\n")
        };
        let old: String = (10..40).map(|id| record(id, "open")).collect();
        let new: String = std::iter::once(record(50, "open"))
            .chain((10..40).map(|id| record(id, if id == 25 { "shut" } else { "open" })))
            .collect();
        let place = |text: &str| text.find("\"id\":25").unwrap() + 120;
        assert_eq!(
            moved(&old, &new, place(&old)),
            (place(&new), Stage::Snippet)
        );
    }
}
