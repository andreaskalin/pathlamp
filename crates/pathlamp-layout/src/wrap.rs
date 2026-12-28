//! Greedy word wrapping of one logical line of units.
//!
//! The [`Builder`](crate::builder::Builder) collects the units of a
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
//!   unit's text is, so an expanded tab is one space unit. The place of a
//!   picture is one unit, and a word though its text is blanks.
//! * A word goes on the current line if it fits; otherwise, if the line
//!   already holds a word, on a new line.
//! * A word wider than a whole line is broken at unit (grapheme)
//!   boundaries: the units that fit stay, the next unit starts a new line.
//!   A unit too wide for the line moves to the next line whole.
//! * A unit that joined the grapheme before it (a spacing mark after
//!   markup) and is moved to a line of its own is measured again as the
//!   first unit of that line, so it has cells there to map. Whether a
//!   unit or a word fits is decided by the cells it has on the line it
//!   would go on, not by those it had where it was collected: a cluster
//!   that joined the space before it is wider at the start of a line.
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
//!   logical line, before wrapping; the word wrap never re-expands a
//!   tab on the line it lands on. The hard wrap of a source line
//!   ([`hard_wrap_items`]) does when a tab starts a row: it is as wide
//!   as it is alone there, and split over rows if that is more than a
//!   row holds.

use std::ops::Range;

use pathlamp_text::{WidthOptions, graphemes, joins, width_of};

use crate::BlockHeight;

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
    /// The class, by its id in the builder's names.
    pub class: u32,
    /// The link, by its id in the builder's names.
    pub link: Option<u32>,
    /// The span style, by its id in the builder's styles.
    pub style: Option<u32>,
    /// Whether it maps to its source: not the continuation of a tab
    /// split over rows by [`hard_wrap_items`].
    pub mapped: bool,
    /// How its text is measured, for the width it adds when the grapheme
    /// before it on a row is not the one it was collected after.
    pub measure: WidthOptions,
    /// Whether it starts a grapheme cluster of its own: it does not join
    /// the grapheme before it.
    pub new_cluster: bool,
    /// Whether it is the place of a picture: blanks, but a word to the
    /// wrapper, that nothing joins.
    pub picture: bool,
}

impl Item {
    fn is_space(&self) -> bool {
        !self.picture && is_space(&self.text)
    }
}

/// Whether a unit of text `text` is whitespace to the wrapper.
pub(crate) fn is_space(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}'))
}

/// The cells `item` adds at the end of the line `row`, which may join
/// the grapheme its style run ends with: a style run is drawn on its
/// own, so `item` joins nothing of another. And whether what follows
/// `item` is still to be measured on its row: `item` ends another cluster
/// than it did where it was collected, unless it starts one of its own
/// in both places. That it adds as many cells does not tell: a regional
/// indicator does, whether it ends a flag or starts one.
fn measure_after_row(row: &[Item], item: &Item) -> (usize, bool) {
    if item.picture {
        return (item.alone, false);
    }
    let style = |i: &Item| (i.class, i.link, i.style);
    let run: Vec<&str> = row
        .iter()
        .rev()
        .take_while(|i| !i.picture && style(i) == style(item))
        .map(|i| i.text.as_str())
        .collect();
    let run: String = run.into_iter().rev().collect();
    measure_after_run(&run, &item.text, item.new_cluster, item.measure)
}

/// What [`measure_after_row`] gives a unit of text `text` at the end of
/// the style run `run`, measured with `measure`, that starts a cluster of
/// its own where it was collected when `new_cluster`.
fn measure_after_run(
    run: &str,
    text: &str,
    new_cluster: bool,
    measure: WidthOptions,
) -> (usize, bool) {
    let last = graphemes(run).last().unwrap_or_default();
    let joined = format!("{last}{text}");
    let added = width_of(&joined, measure).saturating_sub(width_of(last, measure));
    (added, !new_cluster || joins(last, text))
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
    /// was collected after: something before it was left out, or the
    /// cluster the row starts with began before the row.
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

    /// The cells `item` adds if it is placed next on the line `cur`. What
    /// fits is decided by this and not by `item.width`, which is the cells
    /// it added where it was collected. And what `stale` is after it.
    fn added(&self, item: &Item) -> (usize, bool) {
        if self.cur.is_empty() {
            (item.alone, !item.new_cluster)
        } else if self.stale {
            measure_after_row(&self.cur, item)
        } else {
            (item.width, false)
        }
    }

    /// Place `item` next on the line, with what [`Wrapper::added`] gives
    /// for it there.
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

    /// Whether the word `units` fits on the line as it is placed there.
    fn fits(&self, units: &[Item]) -> bool {
        let room = self.room();
        let collected = |units: &[Item]| units.iter().map(|u| u.width).sum::<usize>();
        match units {
            _ if !self.cur.is_empty() && !self.stale => {
                return self.cur_width + collected(units) <= room;
            }
            [first, rest @ ..] if self.cur.is_empty() && first.new_cluster => {
                return first.alone + collected(rest) <= room;
            }
            _ => {}
        }
        // What the units add depends on the ones before them, until the
        // line is no longer stale: place them on a copy of the line,
        // which is at most one line long.
        let mut trial = Wrapper {
            room: [room; 2],
            lines: Vec::new(),
            cur: self.cur.clone(),
            cur_width: self.cur_width,
            has_word: self.has_word,
            stale: true,
        };
        let mut rest = units;
        while let [item, after @ ..] = rest
            && trial.stale
            && trial.cur_width <= room
        {
            let added = trial.added(item);
            trial.place(item.clone(), added);
            rest = after;
        }
        trial.cur_width + collected(rest) <= room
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
        // A word that fits is placed whole; one wider than a whole line
        // is broken before each unit that does not fit.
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

/// Split the units of a logical line into rows of at most the room each
/// has, hard, at unit boundaries, as a code block's line is wrapped:
/// whitespace is kept, and nothing is dropped. A unit that does not fit
/// the row it would join starts the next; the first unit of a row is
/// placed even when wider than the room, with the cells it has alone (a
/// tab is expanded again to them). A unit that follows a cluster split
/// over the row start is measured on its row, as the word wrap does.
/// Always returns at least one row, empty for no units.
pub(crate) fn hard_wrap_items(
    items: Vec<Item>,
    width: usize,
    first_prefix: usize,
    next_prefix: usize,
) -> Vec<Vec<Item>> {
    let room = [
        width.saturating_sub(first_prefix).max(1),
        width.saturating_sub(next_prefix).max(1),
    ];
    let mut rows: Vec<Vec<Item>> = vec![Vec::new()];
    let mut used = 0;
    // As `Wrapper::stale`: the cluster the row starts with began before
    // the row.
    let mut stale = false;
    for mut item in items {
        if stale && let Some(row) = rows.last().filter(|row| !row.is_empty()) {
            (item.width, stale) = measure_after_row(row, &item);
        }
        let limit = |rows: &[Vec<Item>]| room[usize::from(rows.len() > 1)];
        // A row that holds only zero-width units (combining marks) has
        // no visible width: it counts as empty when deciding whether a
        // unit that does not fit starts a new row. Otherwise a tab wider
        // than a row would leave such a row almost empty and start on the
        // next one. The unit then starts on this row, as on an empty one.
        let overflows = item.width > 0 && used + item.width > limit(&rows);
        let starts_row = rows.last().is_some_and(Vec::is_empty) || (overflows && used == 0);
        if !starts_row && overflows {
            rows.push(Vec::new());
            used = 0;
        }
        if !starts_row && !rows.last().is_some_and(Vec::is_empty) {
            used += item.width;
            rows.last_mut().expect("there is a row").push(item);
            continue;
        }
        stale = !item.new_cluster;
        let spaces = item.text.chars().all(|c| c == ' ');
        if spaces && item.alone > limit(&rows) {
            // A tab wider than a row is split over rows, the first
            // piece the one that maps.
            let mut left = item.alone;
            let mut first = true;
            while left > 0 {
                if !first {
                    rows.push(Vec::new());
                }
                let width = left.min(limit(&rows));
                let piece = Item {
                    text: " ".repeat(width),
                    width,
                    alone: width,
                    mapped: item.mapped && first,
                    ..item.clone()
                };
                rows.last_mut().expect("there is a row").push(piece);
                used = width;
                left -= width;
                first = false;
            }
            continue;
        }
        // A tab that starts a row is as wide as it is alone there,
        // and its spaces say so.
        if spaces && item.width != item.alone {
            item.text = " ".repeat(item.alone);
        }
        item.width = item.alone;
        used += item.width;
        rows.last_mut().expect("there is a row").push(item);
    }
    rows
}

/// The rows [`hard_wrap_items`] splits a logical line into, counted as
/// its units come, without keeping them: for a line of one style run and
/// no prefixes, as a piece of a cut line is. Each rule of
/// [`hard_wrap_items`] is followed here as it is there, on the text and
/// the widths a unit has as an [`Item`]; a stretch of printable ASCII is
/// placed a row at a time ([`HardRows::push_plain`]).
pub(crate) struct HardRows {
    /// The room of every row: the width, at least 1.
    room: usize,
    measure: WidthOptions,
    /// The rows before the current one.
    done: usize,
    /// The text of the current row up to where it is neither stale nor
    /// without width, all that is measured of it.
    row: String,
    /// Whether the current row holds a unit.
    filled: bool,
    /// The cells of the current row.
    used: usize,
    /// As in [`hard_wrap_items`]: the cluster the row starts with began
    /// before the row.
    stale: bool,
    widest: usize,
    first_text: Option<usize>,
}

impl HardRows {
    /// No rows yet of a line wrapped at `width`, its text measured with
    /// `measure`.
    pub(crate) fn new(width: usize, measure: WidthOptions) -> Self {
        HardRows {
            room: width.max(1),
            measure,
            done: 0,
            row: String::new(),
            filled: false,
            used: 0,
            stale: false,
            widest: 0,
            first_text: None,
        }
    }

    fn new_row(&mut self) {
        self.widest = self.widest.max(self.used);
        self.done += 1;
        self.row.clear();
        self.filled = false;
        self.used = 0;
    }

    /// Add a unit of `text` and `width` cells to the current row.
    fn put(&mut self, text: &str, width: usize) {
        if !text.is_empty() {
            self.first_text.get_or_insert(self.done);
        }
        // A row turns stale only at its start, or while it has no
        // width (it holds only units of none).
        if self.stale || self.used == 0 {
            self.row.push_str(text);
        }
        self.filled = true;
        self.used += width;
    }

    /// Place the next unit: an item of `text`, `width`, `alone` and
    /// `new_cluster`, as [`hard_wrap_items`] places it.
    pub(crate) fn push(&mut self, text: &str, mut width: usize, alone: usize, new_cluster: bool) {
        if self.stale && self.filled {
            (width, self.stale) = measure_after_run(&self.row, text, new_cluster, self.measure);
        }
        let overflows = width > 0 && self.used + width > self.room;
        let starts_row = !self.filled || (overflows && self.used == 0);
        if !starts_row && overflows {
            self.new_row();
        }
        if !starts_row && self.filled {
            self.put(text, width);
            return;
        }
        self.stale = !new_cluster;
        let spaces = text.chars().all(|c| c == ' ');
        if spaces && alone > self.room {
            let mut left = alone;
            let mut first = true;
            while left > 0 {
                if !first {
                    self.new_row();
                }
                let width = left.min(self.room);
                self.put(&" ".repeat(width), width);
                left -= width;
                first = false;
            }
        } else if spaces && width != alone {
            self.put(&" ".repeat(alone), alone);
        } else {
            self.put(text, alone);
        }
    }

    /// Place the units of `text`, printable ASCII that follows printable
    /// ASCII or nothing on its line: each byte a unit of one cell that
    /// starts a cluster of its own. Those after the row is no longer
    /// stale fill rows of the room each.
    pub(crate) fn push_plain(&mut self, text: &str) {
        let mut rest = text;
        while self.stale && self.filled && !rest.is_empty() {
            self.push(&rest[..1], 1, 1, true);
            rest = &rest[1..];
        }
        if rest.is_empty() {
            return;
        }
        // The next unit either follows the row's or starts a row: the
        // row is not stale after it.
        self.stale = false;
        while !rest.is_empty() {
            if self.filled && self.used >= self.room {
                self.new_row();
            }
            let take = (self.room - self.used).min(rest.len());
            self.put(&rest[..take], take);
            rest = &rest[take..];
        }
    }

    /// The measure of the rows: how many, the first with text, the
    /// widest.
    pub(crate) fn finish(self) -> BlockHeight {
        BlockHeight {
            height: self.done + 1,
            first_text: self.first_text,
            heading_starts: Vec::new(),
            widest: self.widest.max(self.used),
        }
    }
}
