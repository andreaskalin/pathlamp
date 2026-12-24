//! Keeping the place across a reload: finding a position of an old
//! revision of a document again in the new one.
//!
//! Four stages, in order:
//!
//! 1. **Exact**: the offset itself, when the [`CONTEXT`] bytes before
//!    and after it are the same in both texts, and stage 2 does not find
//!    the line somewhere else with a neighbour beside it. (In text that
//!    repeats itself the same bytes can be another record's.)
//!    Nor when the line is there, but longer or shorter by a change before
//!    the offset.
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
//!    A line that is not found is the one that has its number now, if that
//!    is the **same line, changed**: its text is not one the old text had,
//!    and what the two have in common, from their start and from their end,
//!    is at least half of the shorter one. (Of the shorter one, so that a
//!    line may grow or shrink to many times its length, as one-line JSON
//!    does.)
//!
//!    Within the line, when it changed past the snippet or was found so,
//!    the place is told by the same two parts: in the part before the
//!    change it stays, in the part after it, it moves with the end of the
//!    line, and in between it goes to the start of the change. Several
//!    changes in a line are one, from the first to the last.
//! 3. **Heading**: the start of the heading with the anchor's slug, when
//!    the new text still has one.
//! 4. **Line**: the start of the old line number, or of the last line
//!    when the new text is shorter.
//!
//! Plain data in, plain data out: texts, offsets and heading slugs. The
//! caller supplies the headings, so this is the same for every kind of
//! document; a document without headings skips stage 3.

use std::cell::RefCell;
use std::collections::HashMap;

use pathlamp_model::{Anchor, Location, View};
use pathlamp_text::TextStore;

use crate::lines::{Found, Lines, common_end, common_start, line_at, line_start, line_text};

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
    lines: Lines<'a>,
    /// What the pairs of an old and a new line asked for so far have in
    /// common: a long line is compared once, not for each place in it.
    kept: RefCell<HashMap<(usize, usize), Kept>>,
}

/// How many bytes two lines, without the whitespace around them, have in
/// common from their start, and past those from their end; both end on
/// character boundaries.
#[derive(Debug, Clone, Copy)]
struct Kept {
    start: usize,
    end: usize,
}

impl Kept {
    fn of(old: &str, new: &str) -> Kept {
        let start = floor_boundary(old, common_start(old.as_bytes(), new.as_bytes()));
        let mut end = common_end(&old.as_bytes()[start..], &new.as_bytes()[start..]);
        while !old.is_char_boundary(old.len() - end) {
            end -= 1;
        }
        Kept { start, end }
    }

    /// Whether `old` and `new` have enough in common to be one line.
    fn is_same_line(self, old: &str, new: &str) -> bool {
        let both = self.start + self.end;
        both > 0 && 2 * both >= old.len().min(new.len())
    }
}

impl<'a> ReAnchor<'a> {
    pub fn new(
        old: &'a TextStore,
        new: &'a TextStore,
        old_headings: &'a [Heading],
        new_headings: &'a [Heading],
    ) -> Self {
        ReAnchor {
            old,
            new,
            old_headings,
            new_headings,
            lines: Lines::new(old, new),
            kept: RefCell::default(),
        }
    }

    /// Where `offset` of the old text is in the new one, and the stage
    /// that found it. The result is always a valid position there.
    pub fn place(&self, offset: usize) -> (usize, Stage) {
        let offset = floor_boundary(self.old.text(), offset);
        let line = line_at(self.old, offset);
        let itself = self.lines.find(line);
        if exact(self.old.text(), self.new.text(), offset) {
            let here = line_at(self.new, offset);
            let beside = itself.is_none_or(|found| !found.beside || found.line == here);
            let there = itself.map(|found| found.line);
            let there = there.or_else(|| self.changed(line));
            let moves = there == Some(here) && self.moves_with_end(offset, line, here);
            if beside && !moves {
                return (offset, Stage::Exact);
            }
        }
        if let Some(found) = self.by_line(offset, line, itself) {
            return (found, Stage::Snippet);
        }
        if let Some(found) = self.by_heading(offset) {
            return (found, Stage::Heading);
        }
        let line = line.min(self.new.line_count() - 1);
        (line_start(self.new, line), Stage::Line)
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
    fn by_line(&self, offset: usize, line: usize, itself: Option<Found>) -> Option<usize> {
        if let Some(found) = itself {
            return Some(self.in_line(offset, line, found.line));
        }
        let text = line_with_text(self.old, line)?;
        if text == line {
            let there = self.changed(line)?;
            return Some(self.in_line(offset, line, there));
        }
        let found = self.lines.find(text)?;
        Some(self.in_line(offset, text, found.line))
    }

    /// Where `line`, which was not found by its text, is changed.
    fn changed(&self, line: usize) -> Option<usize> {
        let there = self.lines.in_its_place(line)?;
        let (old, new) = self.texts(line, there);
        self.kept(line, there)
            .is_same_line(old, new)
            .then_some(there)
    }

    /// Whether `offset`, on `line`, is after the change that made it the
    /// new line `there`, and that is longer or shorter.
    fn moves_with_end(&self, offset: usize, line: usize, there: usize) -> bool {
        let (old, new) = self.texts(line, there);
        if old.len() == new.len() {
            return false;
        }
        let start = line_start(self.old, line) + lead(line_text(self.old, line));
        offset >= start + old.len() - self.kept(line, there).end
    }

    /// The texts of the old `line` and the new one `there`, without the
    /// whitespace around them.
    fn texts(&self, line: usize, there: usize) -> (&'a str, &'a str) {
        let (old, new) = (line_text(self.old, line), line_text(self.new, there));
        (old.trim(), new.trim())
    }

    fn kept(&self, line: usize, there: usize) -> Kept {
        let mut known = self.kept.borrow_mut();
        *known.entry((line, there)).or_insert_with(|| {
            let (old, new) = self.texts(line, there);
            Kept::of(old, new)
        })
    }

    /// The place in line `there` of the new text that `offset`, on `line`
    /// of the old one or on a blank one below it, has there. In the text of
    /// the line it is told by what the two lines have [in common](Kept).
    /// Outside it (the line's leading whitespace, the whitespace after it or
    /// the empty lines below it) it keeps its distance from the text as long
    /// as what is between the two is found beside the new text too, and else
    /// is clamped to it. On a blank line it keeps its distance from the
    /// line's start, as far as the new one goes.
    fn in_line(&self, offset: usize, line: usize, there: usize) -> usize {
        let (raw, new_raw) = (line_text(self.old, line), line_text(self.new, there));
        let (from, to) = (line_start(self.old, line), line_start(self.new, there));
        let (text, new_text) = self.texts(line, there);
        if text.is_empty() {
            return to + floor_boundary(new_raw, offset - from);
        }
        let start = from + lead(raw);
        let found = to + lead(new_raw);
        let (end, past) = (start + text.len(), found + new_text.len());
        let (old, new) = (self.old.text(), self.new.text());
        if offset < start {
            let between = &old[offset..start];
            match found.checked_sub(between.len()) {
                Some(place) if new.get(place..found) == Some(between) => place,
                _ => found,
            }
        } else if offset > end {
            let between = &old[end..offset];
            match new.get(past..past + between.len()) {
                Some(same) if same == between => past + between.len(),
                _ => past,
            }
        } else {
            let kept = self.kept(line, there);
            if end - offset <= kept.end {
                past - (end - offset)
            } else {
                found + (offset - start).min(kept.start)
            }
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
