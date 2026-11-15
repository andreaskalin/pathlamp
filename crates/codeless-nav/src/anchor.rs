//! Keeping the place across a reload: finding a position of an old
//! revision of a document again in the new one.
//!
//! Four stages, in order:
//!
//! 1. **Exact**: the offset itself, when the [`CONTEXT`] bytes before
//!    and after it are the same in both texts.
//! 2. **Snippet**: the anchor's [snippet](Anchor::snippet), when it
//!    occurs exactly once in the new text as a whole line (from the line
//!    start, after its leading whitespace, to its end, without trailing
//!    whitespace). A snippet cut from a longer line counts where it
//!    starts a line. A snippet inside a longer line is not an
//!    occurrence, and two or more occurrences are not guessed between.
//! 3. **Heading**: the start of the heading with the anchor's slug, when
//!    the new text still has one.
//! 4. **Line**: the start of the old line number, or of the last line
//!    when the new text is shorter.
//!
//! Plain data in, plain data out: texts, offsets and heading slugs. The
//! caller supplies the headings, so this is the same for every kind of
//! document; a document without headings skips stage 3.

use codeless_model::{Anchor, Location, View};
use codeless_text::{PosSpec, TextStore};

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
        heading_slug: headings
            .iter()
            .take_while(|h| h.offset <= offset)
            .last()
            .map(|h| h.slug.clone()),
        snippet: snippet_at(old, offset)
            .map(|(_, s, _)| s.to_owned())
            .unwrap_or_default(),
    }
}

/// Where `offset` of `old` is in `new`, and the stage that found it.
/// The result is always a valid position in `new`.
pub fn re_anchor(
    old: &TextStore,
    new: &TextStore,
    old_headings: &[Heading],
    new_headings: &[Heading],
    offset: usize,
) -> (usize, Stage) {
    let offset = floor_boundary(old.text(), offset);
    let anchor = anchor_of(old, old_headings, offset);
    find(old, new, &anchor, new_headings, offset)
}

/// `location`, a place in `old`, re-anchored to `new`: its `pos`, and
/// its view's top line by re-anchoring the start of that line the same
/// way, so the screen stays on the same section. The horizontal scroll
/// is kept; `anchor` is the one the place was found by. The stage is
/// that of `pos`, the place the reader follows; the top line's is not
/// reported.
pub fn re_anchor_location(
    old: &TextStore,
    new: &TextStore,
    old_headings: &[Heading],
    new_headings: &[Heading],
    location: &Location,
) -> (Location, Stage) {
    let offset = floor_boundary(old.text(), location.pos.offset);
    let anchor = anchor_of(old, old_headings, offset);
    let (found, stage) = find(old, new, &anchor, new_headings, offset);
    let view = location.view.map(|view| {
        let line = view.top_line.clamp(1, old.line_count());
        let top = line_start(old, line);
        let (found, _) = re_anchor(old, new, old_headings, new_headings, top);
        View {
            top_line: pos_at(new, found).line,
            ..view
        }
    });
    let located = Location {
        path: location.path.clone(),
        pos: pos_at(new, found),
        anchor: Some(anchor),
        view,
    };
    (located, stage)
}

fn find(
    old: &TextStore,
    new: &TextStore,
    anchor: &Anchor,
    new_headings: &[Heading],
    offset: usize,
) -> (usize, Stage) {
    if exact(old.text(), new.text(), offset) {
        return (offset, Stage::Exact);
    }
    if let Some(found) = by_snippet(old, new.text(), &anchor.snippet, offset) {
        return (found, Stage::Snippet);
    }
    let heading = anchor.heading_slug.as_deref().and_then(|slug| {
        new_headings
            .iter()
            .find(|h| h.slug == slug)
            .map(|h| h.offset)
            .filter(|&o| new.text().is_char_boundary(o))
    });
    if let Some(found) = heading {
        return (found, Stage::Heading);
    }
    let line = pos_at(old, offset).line.min(new.line_count());
    (line_start(new, line), Stage::Line)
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

/// Stage 2: the snippet occurs exactly once in `new` as a whole line
/// (see [`occurrences`]). The offset keeps
/// its distance from the start of the snippet as long as the old text
/// between the two is found beside the occurrence too (the line's
/// leading whitespace, or the empty lines below the snippet's line);
/// otherwise it is clamped into the snippet.
fn by_snippet(old: &TextStore, new: &str, snippet: &str, offset: usize) -> Option<usize> {
    if snippet.is_empty() {
        return None;
    }
    let (start, _, cut) = snippet_at(old, offset)?;
    let mut found_at = occurrences(new, snippet, cut);
    let found = found_at.next()?;
    if found_at.next().is_some() {
        return None;
    }
    let end = start + snippet.len();
    let text = old.text();
    let landed = if offset < start {
        let between = &text[offset..start];
        found
            .checked_sub(between.len())
            .filter(|&s| new.get(s..found) == Some(between))
    } else if offset > end {
        let between = &text[end..offset];
        let past = found + snippet.len();
        new.get(past..past + between.len())
            .filter(|&b| b == between)
            .map(|_| past + between.len())
    } else {
        Some(found + (offset - start))
    };
    Some(landed.unwrap_or_else(|| {
        if offset < start {
            found
        } else {
            found + snippet.len()
        }
    }))
}

/// The offsets in `text` where `snippet` is a whole trimmed line: it
/// starts the line after its leading whitespace and nothing but
/// whitespace follows it. A `cut` snippet (cut from a longer line)
/// cannot be a whole line, so there it only has to start the trimmed
/// line.
fn occurrences<'a>(text: &'a str, snippet: &'a str, cut: bool) -> impl Iterator<Item = usize> + 'a {
    let mut line_start = 0;
    text.split_inclusive('\n').filter_map(move |line| {
        let start = line_start;
        line_start += line.len();
        let trimmed = line.trim_start();
        let rest = trimmed.strip_prefix(snippet)?;
        (cut || rest.trim_end().is_empty()).then(|| start + line.len() - trimmed.len())
    })
}

/// The snippet of `offset`, the offset it starts at in `old` and whether
/// it was cut from a longer line; `None` when no line at or above has
/// text.
fn snippet_at(old: &TextStore, offset: usize) -> Option<(usize, &str, bool)> {
    let mut line = pos_at(old, offset).line;
    loop {
        let start = line_start(old, line);
        let text = old.line_text(line).unwrap_or("");
        let trimmed = text.trim_start();
        let lead = text.len() - trimmed.len();
        let trimmed = trimmed.trim_end();
        if !trimmed.is_empty() {
            let cut = floor_boundary(trimmed, SNIPPET_MAX);
            return Some((start + lead, trimmed[..cut].trim_end(), cut < trimmed.len()));
        }
        if line == 1 {
            return None;
        }
        line -= 1;
    }
}

fn pos_at(text: &TextStore, offset: usize) -> codeless_text::Pos {
    text.offset_to_pos(offset)
        .expect("offsets here are on character boundaries within the text")
}

fn line_start(text: &TextStore, line: usize) -> usize {
    text.pos_to_offset(&PosSpec::at_line_col(line, 1))
        .expect("lines here are within the text")
}

/// `offset`, at most the length of `text`, moved back to a character
/// boundary.
fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}
