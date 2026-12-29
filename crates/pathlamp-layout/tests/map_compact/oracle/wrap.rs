//! Greedy word wrapping of one logical line of units.
//!
//! The [`Builder`](crate::oracle::builder::Builder) collects the units of a
//! logical line (the text between two `break` spans or line endings) and
//! calls [`wrap_items`] to split them into physical lines. Wrapping works
//! on units, never on strings, so each unit keeps its source range and the
//! position map stays exact: the map is built from the units of the
//! physical lines that come out.
//!
//! # Rules
//!
//! * A *word* is a run of consecutive non-whitespace units, a *space* a
//!   run of whitespace units (a no-break space is not whitespace). A
//!   space is whitespace to the wrapper when every character of the
//!   unit's text is, so an expanded tab is one space unit.
//! * A word goes on the current line if it fits; otherwise, if the line
//!   already holds a word, on a new line.
//! * A word wider than a whole line is broken at unit (grapheme)
//!   boundaries: the units that fit stay, the next unit starts a new line.
//!   A unit too wide for the line moves to the next line whole.
//! * A unit that joined the grapheme before it (a spacing mark after
//!   markup) and is moved to a line of its own is measured again as the
//!   first unit of that line, so it has cells there to map. Whether a
//!   unit or a word fits is decided by the cells it has on the line it
//!   would go on, not by those it had where it was collected. A unit
//!   joins the grapheme before it only inside a style run (class, link):
//!   each run is drawn on its own.
//! * The one case a line is wider than the width: a line's first unit
//!   is placed even if it is wider than the room (a 2-wide grapheme at
//!   width 1, or any text when the prefix is as wide as the width). Every
//!   line then makes progress, so no text is dropped and layout ends.
//! * Whitespace that would overflow a line is dropped, as is whitespace
//!   at the start of a continuation line and whitespace at the end of a
//!   line that wrapping ended. That is the only text wrapping drops.
//!   Whitespace at the start of a logical line is kept
//!   when the first word fits after it, and dropped when it does not.
//! * `width` 0 behaves like 1.
//! * Tabs were expanded by the builder by column from the start of the
//!   logical line, before wrapping; a tab is never re-expanded on the
//!   line it lands on.

use std::ops::Range;

use pathlamp_text::{WidthOptions, graphemes, joins, width_of};

/// One unit of a logical line: a rendered grapheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub text: String,
    /// Display cells added to the line it was collected on.
    pub width: usize,
    /// Display cells it has at the start of a line, without the
    /// grapheme before it to join.
    pub alone: usize,
    pub source: Range<usize>,
    pub class: String,
    pub link: Option<String>,
    /// How its text is measured, for the width it adds when the grapheme
    /// before it on a row is not the one it was collected after.
    pub measure: WidthOptions,
    /// Whether it starts a grapheme cluster of its own: it does not join
    /// the grapheme before it.
    pub new_cluster: bool,
    /// Whether it maps to its source: not what is added round an image.
    pub mapped: bool,
}

impl Item {
    fn is_space(&self) -> bool {
        is_space(&self.text)
    }
}

/// Whether a unit of text `text` is whitespace to the wrapper.
pub(crate) fn is_space(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}'))
}

/// The cells `item` adds at the end of the row `row`, which may join the
/// grapheme its style run ends with, and whether what follows `item` is
/// still to be measured on its row.
fn measure_after_row(row: &[Item], item: &Item) -> (usize, bool) {
    let style = |i: &Item| (i.class.clone(), i.link.clone());
    let run: Vec<&str> = row
        .iter()
        .rev()
        .take_while(|i| style(i) == style(item))
        .map(|i| i.text.as_str())
        .collect();
    let run: String = run.into_iter().rev().collect();
    let last = graphemes(&run).last().unwrap_or_default();
    let joined = format!("{last}{}", item.text);
    let added = width_of(&joined, item.measure).saturating_sub(width_of(last, item.measure));
    (added, !item.new_cluster || joins(last, &item.text))
}

struct Wrapper {
    /// Room for units on the first line and on the other lines: the
    /// width less the prefix.
    room: [usize; 2],
    lines: Vec<Vec<Item>>,
    cur: Vec<Item>,
    cur_width: usize,
    has_word: bool,
    /// Whether the next item may follow a grapheme other than the one it
    /// was collected after.
    stale: bool,
}

impl Wrapper {
    fn room(&self) -> usize {
        self.room[usize::from(!self.lines.is_empty())]
    }

    /// End the line, without the whitespace that trails it.
    fn new_line(&mut self) {
        while self.cur.last().is_some_and(Item::is_space) {
            self.cur.pop();
        }
        self.lines.push(std::mem::take(&mut self.cur));
        self.cur_width = 0;
        self.has_word = false;
        self.stale = false;
    }

    /// The cells `item` adds if it is placed next on the line, and what
    /// `stale` is after it.
    fn added(&self, item: &Item) -> (usize, bool) {
        if self.cur.is_empty() {
            (item.alone, !item.new_cluster)
        } else if self.stale {
            measure_after_row(&self.cur, item)
        } else {
            (item.width, false)
        }
    }

    fn place(&mut self, mut item: Item, (added, stale): (usize, bool)) {
        self.stale = stale;
        item.width = added;
        self.cur_width += added;
        self.cur.push(item);
    }

    fn space(&mut self, units: Vec<Item>) {
        for item in units {
            let continuation_start = !self.lines.is_empty() && !self.has_word;
            let added = self.added(&item);
            if !continuation_start && self.cur_width + added.0 <= self.room() {
                self.place(item, added);
            } else {
                self.stale = true;
            }
        }
    }

    /// Whether the word `units` fits the line as it is placed there:
    /// each unit is placed, one after the other, on a copy of the line.
    fn fits(&self, units: &[Item]) -> bool {
        let mut trial = Wrapper {
            room: self.room,
            lines: self.lines.clone(),
            cur: self.cur.clone(),
            cur_width: self.cur_width,
            has_word: self.has_word,
            stale: self.stale,
        };
        for item in units {
            let added = trial.added(item);
            trial.place(item.clone(), added);
        }
        trial.cur_width <= self.room()
    }

    fn word(&mut self, units: Vec<Item>) {
        if !self.fits(&units) {
            if self.has_word {
                self.new_line();
            } else {
                // Only the leading whitespace of a logical line is here.
                self.cur.clear();
                self.cur_width = 0;
                self.stale = false;
            }
        }
        for item in units {
            let mut added = self.added(&item);
            if self.cur_width + added.0 > self.room() && !self.cur.is_empty() {
                self.new_line();
                added = self.added(&item);
            }
            self.place(item, added);
        }
        self.has_word = true;
    }
}

/// Split the units of a logical line into physical lines, see the module
/// docs.
///
/// # Attribution
///
/// Ported from `wrap_spans` in markless 0.9.29, `src/document/parser.rs`.
///
/// markless is MIT licensed: Copyright (c) 2026 Josh V. Permission is
/// hereby granted, free of charge, to any person obtaining a copy of that
/// software and associated documentation files, to deal in it without
/// restriction, subject to the copyright notice and this permission
/// notice being included in all copies or substantial portions of it. The
/// software is provided "as is", without warranty of any kind. The full
/// licence text is in the `LICENSE` file of the markless crate, and at
/// <https://github.com/jvanderberg/markless>.
///
/// Modifications: it works on units (a rendered grapheme with its source
/// range, class and link) instead of styled strings, so positions map
/// back to the source; a word longer than the line is broken at grapheme
/// boundaries instead of overflowing; whitespace at the end of a wrapped
/// line is dropped; the prefixes are applied by the builder as unmapped
/// units; whitespace that overflows a line is dropped without starting
/// an empty line; leading whitespace of a
/// logical line is kept when the first word fits after it.
///
/// # Parameters
///
/// `first_prefix` and `next_prefix` are the display widths of the
/// prefixes of the logical line's first physical line and of the others.
/// Always returns at least one line, empty for no units.
pub(crate) fn wrap_items(
    items: Vec<Item>,
    width: usize,
    first_prefix: usize,
    next_prefix: usize,
) -> Vec<Vec<Item>> {
    let mut w = Wrapper {
        room: [
            width.saturating_sub(first_prefix),
            width.saturating_sub(next_prefix),
        ],
        lines: Vec::new(),
        cur: Vec::new(),
        cur_width: 0,
        has_word: false,
        stale: false,
    };
    let mut token: Vec<Item> = Vec::new();
    let mut token_space = false;
    for item in items {
        let space = item.is_space();
        if !token.is_empty() && space != token_space {
            let done = std::mem::take(&mut token);
            if token_space {
                w.space(done)
            } else {
                w.word(done)
            }
        }
        token_space = space;
        token.push(item);
    }
    if !token.is_empty() {
        if token_space {
            w.space(token)
        } else {
            w.word(token)
        }
    }
    w.lines.push(w.cur);
    w.lines
}
