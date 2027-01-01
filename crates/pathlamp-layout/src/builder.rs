//! Building lines unit by unit.
//!
//! Every block module emits its text through a [`Builder`], one grapheme
//! at a time with the source range it came from. The builder is the one
//! place where text becomes run text, so it is where sanitising, tab
//! expansion and display width are applied:
//!
//! * a grapheme is sanitised with [`pathlamp_text::sanitise`], so no raw
//!   control, escape or bidi character can reach a [`Run`];
//! * a tab expands to spaces up to the next tab stop, counted in display
//!   columns from the start of the line;
//! * a line ending (`\n` or `\r\n`, as inline HTML can hold) ends the line
//!   and starts the next one, so no run holds a newline;
//! * a unit is as wide as the display width it adds to the line: a
//!   grapheme that markup split across spans (`*世*` and a spacing mark
//!   after it) is measured as the one grapheme the terminal shows.
//!
//! Consecutive units with the same class, link and style share one run.
//!
//! # Compactness
//!
//! A unit is collected as an [`Item`] that names its class and link by
//! a small id into the builder's [`Names`], not by a string of its own;
//! the string is cloned once per run. A stretch of units of one cell
//! and one byte of source each, as plain ASCII text is, becomes one
//! linear unit of the position map (see [`push_unit`]).
//!
//! # Wrapping and prefixes
//!
//! Units are collected per *logical line* (up to a `break` or line
//! ending). When the logical line ends, [`wrap_items`] splits it into
//! physical lines at the layout width, and each becomes a [`Line`]. With
//! no wrapping set (see [`Builder::set_wrap`]) a logical line is one
//! physical line, as for the source lines of a code block.
//!
//! A [`Prefix`] is rendered text (a list marker, hanging-indent spaces, a
//! quote bar) at the start of every physical line: the *first* prefix on
//! the first line of the block, the *next* prefix on all others,
//! including the first line after a `break`. Prefix text is a run of its
//! own class and is counted in the width. All the prefixes of a line are
//! one unit whose source is `None`: their cells map to no source offset. Tabs
//! are expanded by column from the start of the text, after the prefix.
//!
//! The rows of a block share the runs of their prefixes ([`Runs`]), as there
//! can be one for each of 48 levels: they are drawn once ([`Drawn`]) and kept
//! until the containers or the wrapping change.
//!
//! What the containers put before a line, the builder's *context*, leaves the
//! text [`TEXT_ROOM`] columns, or half of the width if that is less. Where all of it
//! takes more, the outermost of its prefixes are left out, whole ones and
//! no more than it takes ([`Builder::outermost_drawn`]). That is said when a
//! container is entered, so all rows of a block have the same.
//!
//! Lines are broken softly (at words, see [`Builder::set_wrap`]) or
//! hard (at units, keeping whitespace, see [`Builder::set_hard_wrap`]);
//! [`Builder::set_hanging`] breaks hard behind prefixes, as a formatted
//! row's continuation lines hang at its indent.

use crate::formula::{Fitting, Pictures};
use crate::map::{Unit, push_unit};
use crate::wrap::{Item, hard_wrap_items, wrap_items};
use crate::{
    BlockId, CodeLayout, DrawnId, Glyphs, InlinePicture, LayoutOptions, Line, PictureRow, Run,
    Runs, TableLayout,
};
use pathlamp_model::{Block, SpanStyle};
use pathlamp_text::{
    Pos, Range, TextStore, grapheme_width, graphemes, joins, next_tab_stop, sanitise, width_of,
};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

/// The columns that text has however many containers it is in, in a window
/// twice as wide or wider.
const TEXT_ROOM: usize = 8;

/// Text at the start of a wrapped line that is not from the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prefix {
    pub text: String,
    pub class: String,
}

/// Prefixes as they are drawn before a row.
#[derive(Clone, Default)]
struct Drawn {
    /// Their runs, which all rows behind them share; `None` without any.
    runs: Option<Arc<Vec<Run>>>,
    width: usize,
}

/// The class names and link ids of a builder's items, each stored once:
/// an item names them by their index here.
#[derive(Default)]
struct Names {
    names: Vec<String>,
    ids: HashMap<String, u32>,
}

impl Names {
    /// The id of `name`, added if it is new.
    fn id(&mut self, name: &str) -> u32 {
        if let Some(&id) = self.ids.get(name) {
            return id;
        }
        let id = u32::try_from(self.names.len()).expect("fewer than 2^32 names");
        self.names.push(name.to_string());
        self.ids.insert(name.to_string(), id);
        id
    }

    fn name(&self, id: u32) -> &str {
        &self.names[id as usize]
    }
}

/// The span styles of a builder's items, each stored once, as [`Names`]
/// stores the classes.
#[derive(Default)]
struct Styles {
    styles: Vec<SpanStyle>,
    ids: HashMap<SpanStyle, u32>,
}

impl Styles {
    fn id(&mut self, style: &SpanStyle) -> u32 {
        if let Some(&id) = self.ids.get(style) {
            return id;
        }
        let id = u32::try_from(self.styles.len()).expect("fewer than 2^32 styles");
        self.styles.push(style.clone());
        self.ids.insert(style.clone(), id);
        id
    }

    fn style(&self, id: u32) -> &SpanStyle {
        &self.styles[id as usize]
    }
}

/// Whether `s` is one printable ASCII character: one byte of source
/// that is shown as itself, one cell wide, and never joins printable
/// ASCII before or after it into one grapheme (a prepended mark before
/// it can join it).
fn printable_ascii(s: &str) -> bool {
    matches!(s.as_bytes(), [b' '..=b'~'])
}

/// Spaces a tab is shown as, borrowed while it is no wider than this.
const SPACES: &str = "                                                                ";

/// The spaces a tab shows as at column `col`, and how many.
fn tab(col: usize, options: &LayoutOptions) -> (Cow<'static, str>, usize) {
    let width = next_tab_stop(col, options.tab_width) - col;
    let spaces = SPACES
        .get(..width)
        .map_or_else(|| Cow::Owned(" ".repeat(width)), Cow::Borrowed);
    (spaces, width)
}

/// The text the grapheme `g` shows at column `col` of a line whose last
/// grapheme so far is `last`, and the display width it adds to the line,
/// with `options`; `last` becomes the line's last grapheme, in the same
/// buffer. Plain text that does not join the grapheme before it, the
/// common case, is itself and one cell wide, without measuring.
pub(crate) fn shown<'g>(
    g: &'g str,
    col: usize,
    last: &mut String,
    options: &LayoutOptions,
) -> (Cow<'g, str>, usize) {
    #[cfg(test)]
    tests::SHOWN.with(|count| count.set(count.get() + 1));
    let plain_last = last.is_empty() || printable_ascii(last);
    // A tab whose first space does not join the grapheme before adds
    // its spaces, which end the line: what the join measures.
    if g == "\t" && (plain_last || !joins(last, " ")) {
        last.clear();
        last.push(' ');
        return tab(col, options);
    }
    let plain = printable_ascii(g) && plain_last;
    if g != "\t" && (plain || apart(g, last)) {
        let (width, end) = if printable_ascii(g) {
            (1, g)
        } else {
            alone(g, options)
        };
        last.clear();
        last.push_str(end);
        return (Cow::Borrowed(g), width);
    }
    let (text, width, next) = measure(g, col, last, options);
    last.clear();
    last.push_str(&next);
    (Cow::Owned(text), width)
}

/// Whether `g` is shown as itself and does not join the grapheme `last`
/// before it: then it adds what it is wide alone, and its last grapheme
/// is the line's last ([`alone`]).
fn apart(g: &str, last: &str) -> bool {
    matches!(sanitise(g), Cow::Borrowed(_)) && !joins(last, g)
}

/// The width of `g`, the sum of its graphemes' widths, and its last
/// grapheme: what it adds to a line it does not join, as [`width_of`]
/// measures the join.
fn alone<'g>(g: &'g str, options: &LayoutOptions) -> (usize, &'g str) {
    // One character, as most graphemes are, is one grapheme.
    if g.chars().nth(1).is_none() {
        return (grapheme_width(g, options.width), g);
    }
    graphemes(g).fold((0, ""), |(width, _), part| {
        (width + grapheme_width(part, options.width), part)
    })
}

/// The text and display width `g` adds at column `col` of a line whose
/// last grapheme so far is `last`, with `options`, and the new last
/// grapheme: measured as the join of the two.
fn measure(g: &str, col: usize, last: &str, options: &LayoutOptions) -> (String, usize, String) {
    // A tab is shown as its spaces, which join the grapheme before as any
    // text does.
    let text = if g == "\t" {
        tab(col, options).0.into_owned()
    } else {
        sanitise(g).into_owned()
    };
    let joined = format!("{last}{text}");
    let measure = |s: &str| width_of(s, options.width);
    let width = measure(&joined).saturating_sub(measure(last));
    let last = graphemes(&joined).last().unwrap_or_default().to_string();
    (text, width, last)
}

/// The display width `g` adds at column `col` after the grapheme `last`,
/// with `options`, as [`measure`] gives it, allocating only where the
/// two join or `g` is not shown as itself.
fn width_after(g: &str, col: usize, last: &str, options: &LayoutOptions) -> usize {
    if printable_ascii(g) && (last.is_empty() || printable_ascii(last)) {
        1
    } else if g == "\t" && (last.is_empty() || printable_ascii(last)) {
        next_tab_stop(col, options.tab_width) - col
    } else if g != "\t" && apart(g, last) {
        alone(g, options).0
    } else {
        measure(g, col, last, options).1
    }
}

/// A grapheme as a line collects it: what [`Item`] has of it.
pub(crate) struct Collected<'g> {
    /// The text it shows.
    pub text: Cow<'g, str>,
    /// The display width it adds to the line.
    pub width: usize,
    /// The display width it has at the start of a line.
    pub alone: usize,
    /// Whether it starts a grapheme cluster of its own.
    pub new_cluster: bool,
}

/// The grapheme `g` collected at column `col` of a line whose last
/// grapheme so far is `last` (of the same style run), with `options`;
/// `last` becomes the line's last grapheme, as in [`shown`].
pub(crate) fn collect<'g>(
    g: &'g str,
    col: usize,
    last: &mut String,
    options: &LayoutOptions,
) -> Collected<'g> {
    // Whether it starts a grapheme cluster of its own, found before
    // `shown` makes it the line's last grapheme.
    let new_cluster = last.is_empty()
        || if g == "\t" {
            printable_ascii(last)
        } else {
            (printable_ascii(g) && printable_ascii(last)) || apart(g, last)
        };
    let (text, width) = shown(g, col, last, options);
    Collected {
        text,
        width,
        alone: width_after(g, 0, "", options),
        new_cluster,
    }
}

/// How the lines of the block being laid out are broken.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Breaking {
    /// At word boundaries, dropping whitespace at a break.
    Soft,
    /// Hard at the width, at unit boundaries, keeping whitespace.
    Hard,
    /// Never: a logical line is one line.
    Never,
}

/// The prefixes of the block being laid out, and how it is broken.
struct Wrapping {
    first: Vec<Prefix>,
    next: Vec<Prefix>,
    breaking: Breaking,
}

/// A logical line being built.
struct Open {
    block: BlockId,
    start: usize,
    /// Whether this is the block's first logical line.
    first: bool,
    items: Vec<Item>,
    col: usize,
    /// The line's last grapheme so far.
    last: String,
}

/// Collects the lines of one or more blocks and their units.
pub(crate) struct Builder<'a> {
    text: &'a TextStore,
    /// Shared with the builders of the cells of a table.
    options: Arc<LayoutOptions>,
    /// The pictures within the lines of the block being laid out.
    pictures: Arc<Pictures>,
    /// The columns a picture within a line has at the most, whatever room the
    /// line has.
    widest_picture: usize,
    width: usize,
    wrapping: Option<Wrapping>,
    /// Whether a logical line with no wrapping set is broken hard at
    /// the layout width (see [`Builder::set_hard_wrap`]).
    hard_wrap: bool,
    glyphs: Glyphs,
    /// Whether the text is a delimited file's
    /// (see [`Builder::set_delimited`]).
    delimited: bool,
    /// Prefixes of the enclosing containers, outermost first.
    context: Vec<Prefix>,
    /// Replacements of context entries (by index) for the next line.
    lead: Vec<(usize, Vec<Prefix>)>,
    /// For each context entry, how many of the outermost are left out on the
    /// lines within it.
    left_out: Vec<usize>,
    /// The context without leads as it is drawn, once a row has asked for it:
    /// forgotten when a container is entered or left, or what is left out
    /// changes.
    context_drawn: Option<Drawn>,
    /// The context and the block's own prefixes of every row but the first:
    /// forgotten with [`Builder::context_drawn`] and when the wrapping is set.
    next_drawn: Option<Drawn>,
    /// Lists enclosing the block being laid out.
    pub list_depth: usize,
    pub lines: Vec<Line>,
    pub units: Vec<Vec<Unit>>,
    pub tables: Vec<TableLayout>,
    pub code_blocks: Vec<CodeLayout>,
    /// The cells every code block and formula laid out has for a drawing
    /// ([`crate::code_rooms`]).
    pub code_rooms: Vec<(BlockId, usize)>,
    /// Whether [`Builder::code_rooms`] is all that is wanted: the text of a
    /// paragraph, which has no part in them, is left out.
    pub only_rooms: bool,
    /// Whether the lines are only to be measured: of the rows of a drawing the
    /// widest stands for them all, and [`Builder::rows_left_out`] has the others.
    pub only_heights: bool,
    /// After how many lines rows of a drawing were left out, and how many.
    pub rows_left_out: Vec<(usize, usize)>,
    open: Option<Open>,
    /// The classes and links of the items collected.
    names: Names,
    /// The span styles of the items collected.
    styles: Styles,
    /// The last position `range` resolved, as (offset, line, column): the
    /// next one usually follows it on the same line, and counting from it
    /// keeps a very long line linear instead of quadratic.
    last_pos: std::cell::Cell<Option<(usize, usize, usize)>>,
}

impl<'a> Builder<'a> {
    /// A builder that wraps at `width` where wrapping is set.
    pub fn new(text: &'a TextStore, options: LayoutOptions, width: usize) -> Self {
        Builder::sharing(text, Arc::new(options), width)
    }

    fn sharing(text: &'a TextStore, options: Arc<LayoutOptions>, width: usize) -> Self {
        Builder {
            text,
            options,
            pictures: Arc::default(),
            widest_picture: usize::MAX,
            width,
            wrapping: None,
            hard_wrap: false,
            glyphs: Glyphs::Unicode,
            delimited: false,
            context: Vec::new(),
            lead: Vec::new(),
            left_out: Vec::new(),
            context_drawn: None,
            next_drawn: None,
            list_depth: 0,
            lines: Vec::new(),
            units: Vec::new(),
            tables: Vec::new(),
            code_blocks: Vec::new(),
            code_rooms: Vec::new(),
            only_rooms: false,
            only_heights: false,
            rows_left_out: Vec::new(),
            open: None,
            names: Names::default(),
            styles: Styles::default(),
            last_pos: std::cell::Cell::new(None),
        }
    }

    /// An empty builder over the same text, options, glyph set and rules, of
    /// layout width `width` and without containers: for laying out a
    /// piece of a line (a table cell) on its own. The piece is measured
    /// from an empty line: the renderer draws each style run on its own,
    /// so a cell does not join the padding before it.
    pub fn scratch(&self, width: usize) -> Builder<'a> {
        let mut b = Builder::sharing(self.text, Arc::clone(&self.options), width);
        b.pictures = Arc::clone(&self.pictures);
        b.widest_picture = self.widest_picture;
        b.glyphs = self.glyphs;
        b.delimited = self.delimited;
        b
    }

    /// The mode the options give the block `id`, if any.
    pub fn block_mode(&self, id: &str) -> Option<crate::BlockMode> {
        self.options.block_modes.get(id).copied()
    }

    /// The rows of the drawing the options give the code block `id`, if any.
    pub fn drawing(&self, id: &str) -> Option<std::sync::Arc<pathlamp_draw::TextDrawing>> {
        match self.options.drawings.get(&id.into())? {
            crate::Drawing::Text(rows) => Some(std::sync::Arc::clone(rows)),
            crate::Drawing::Picture(_) => None,
        }
    }

    /// The size of the room of the picture the options give `of`, if any.
    pub fn picture(&self, of: &DrawnId) -> Option<crate::PictureSize> {
        match self.options.drawings.get(of)? {
            crate::Drawing::Picture(size) => Some(size.bounded()),
            crate::Drawing::Text(_) => None,
        }
    }

    /// Has the pictures within the lines of `block`, which is laid out next,
    /// be those the options give. The ones there were are returned.
    pub fn enter(&mut self, block: &Block) -> Arc<Pictures> {
        let drawings = &self.options.drawings;
        if drawings.is_empty() {
            // None then, and none now.
            return Arc::clone(&self.pictures);
        }
        let pictures = Pictures::of(block, drawings);
        self.set_pictures(Arc::new(pictures))
    }

    /// Goes back to the pictures there were before a block was entered.
    pub fn set_pictures(&mut self, pictures: Arc<Pictures>) -> Arc<Pictures> {
        std::mem::replace(&mut self.pictures, pictures)
    }

    /// Lays a picture within a line that has more than `cols` columns out as
    /// its source from now on.
    pub fn set_widest_picture(&mut self, cols: usize) {
        self.widest_picture = cols;
    }

    /// The pictures that stand for formulas in a cell of a table, which is as
    /// wide as they ask for.
    pub fn pictures(&self) -> Fitting {
        Fitting {
            pictures: Arc::clone(&self.pictures),
            most: self.widest_picture,
        }
    }

    /// The pictures that stand for formulas in the line that is open: those no
    /// wider than all of a line behind its prefix.
    pub fn pictures_that_fit(&self) -> Fitting {
        let mut fitting = self.pictures();
        if !self.pictures.is_empty() {
            fitting.most = fitting.most.min(self.line_room());
        }
        fitting
    }

    fn line_room(&self) -> usize {
        let own = match &self.wrapping {
            Some(wrapping) if wrapping.breaking != Breaking::Never => {
                let [first, next] = [&wrapping.first, &wrapping.next].map(|p| self.prefix_width(p));
                first.max(next)
            }
            None if self.hard_wrap => 0,
            _ => return usize::MAX,
        };
        self.width.saturating_sub(self.context_width() + own)
    }

    /// Whether the options give any drawing.
    pub fn has_drawings(&self) -> bool {
        !self.options.drawings.is_empty()
    }

    /// Whether the lines of a source or text document are wrapped
    /// ([`crate::LayoutOptions::wrap_lines`]).
    pub fn wraps_lines(&self) -> bool {
        self.options.wrap_lines
    }

    /// The plan of formatted data the options give
    /// ([`crate::LayoutOptions::format`]).
    pub fn format(&self) -> Option<&std::sync::Arc<pathlamp_data::Plan>> {
        self.options.format.as_ref()
    }

    /// The columns a client draws before a directory entry
    /// ([`crate::LayoutOptions::entry_lead`]).
    pub fn entry_lead(&self) -> usize {
        self.options.entry_lead
    }

    /// Whether a soft break is laid out as a space
    /// ([`crate::LayoutOptions::join_lines`]).
    pub fn joins_lines(&self) -> bool {
        self.options.join_lines
    }

    /// Whether a framed code block has a line-number gutter
    /// ([`crate::LayoutOptions::code_line_numbers`]).
    pub fn numbers_code(&self) -> bool {
        self.options.code_line_numbers
    }

    /// How display width is measured ([`crate::LayoutOptions::width`]).
    pub fn width_options(&self) -> pathlamp_text::WidthOptions {
        self.options.width
    }

    /// The glyph set markers, bars and frames are drawn with.
    pub fn set_glyphs(&mut self, glyphs: Glyphs) {
        self.glyphs = glyphs;
    }

    pub fn glyphs(&self) -> Glyphs {
        self.glyphs
    }

    /// Set whether the text is a delimited file's: then spans are aligned
    /// with it by the rules of its fields, not by those of markdown.
    pub fn set_delimited(&mut self, delimited: bool) {
        self.delimited = delimited;
    }

    pub fn is_delimited(&self) -> bool {
        self.delimited
    }

    /// The text being laid out.
    pub fn text(&self) -> &TextStore {
        self.text
    }

    /// Start every line that follows with `prefix`, until [`pop_context`].
    ///
    /// [`pop_context`]: Builder::pop_context
    pub fn push_context(&mut self, prefix: Prefix) {
        self.context.push(prefix);
        self.left_out.push(self.outermost_drawn());
        self.forget_drawn();
    }

    pub fn pop_context(&mut self) {
        self.context.pop();
        self.left_out.pop();
        self.forget_drawn();
        let depth = self.context.len();
        self.lead.retain(|(i, _)| *i < depth);
    }

    /// On the next physical line, show `lead` in place of the innermost
    /// context entry.
    pub fn set_lead(&mut self, lead: Vec<Prefix>) {
        let at = self.context.len().checked_sub(1).expect("a context entry");
        self.lead.push((at, lead));
        self.left_out[at] = self.outermost_drawn();
        self.forget_drawn();
    }

    /// The rows that follow have other prefixes than those before.
    fn forget_drawn(&mut self) {
        self.context_drawn = None;
        self.next_drawn = None;
    }

    /// Draw the innermost context entry whatever room it leaves.
    pub fn keep_innermost(&mut self) {
        let before = self.context.len().saturating_sub(1);
        if let Some(left_out) = self.left_out.last_mut() {
            *left_out = before.min(*left_out);
        }
        self.forget_drawn();
    }

    /// The first of the context entries that are drawn: with those before it,
    /// the text within all of them would have too few columns. A lead counts
    /// where it is wider than its entry.
    fn outermost_drawn(&self) -> usize {
        let most = self.width - TEXT_ROOM.min(self.width / 2);
        let mut cells = 0;
        let mut first = self.context.len();
        while first > 0 {
            let entry = std::slice::from_ref(&self.context[first - 1]);
            let lead = self.lead.iter().find(|(at, _)| *at == first - 1);
            let lead = lead.map_or(0, |(_, lead)| self.prefix_width(lead));
            cells += self.prefix_width(entry).max(lead);
            if cells > most {
                break;
            }
            first -= 1;
        }
        first
    }

    /// How many of the outermost context entries are left out.
    fn left_out(&self) -> usize {
        self.left_out.last().copied().unwrap_or(0)
    }

    /// Whether a lead is still waiting for its line.
    pub fn lead_pending(&self) -> bool {
        !self.lead.is_empty()
    }

    /// The context prefixes, with the pending leads if `lead`.
    fn context_prefixes(&mut self, lead: bool) -> Vec<Prefix> {
        let leads = if lead {
            std::mem::take(&mut self.lead)
        } else {
            Vec::new()
        };
        let mut out = Vec::new();
        for (i, p) in self.context.iter().enumerate().skip(self.left_out()) {
            match leads.iter().find(|(at, _)| *at == i) {
                Some((_, l)) => out.extend(l.iter().cloned()),
                None => out.push(p.clone()),
            }
        }
        out
    }

    /// The context without leads as it is drawn, the same for every row until
    /// it changes.
    fn before_all(&mut self) -> Drawn {
        if self.context_drawn.is_none() {
            let context = &self.context[self.left_out()..];
            self.context_drawn = Some(self.drawn(context));
        }
        self.context_drawn.clone().unwrap_or_default()
    }

    /// What is drawn before every row of the block but its first.
    fn before_next(&mut self) -> Drawn {
        let own = self.wrapping.as_ref().map_or(&[][..], |w| &w.next);
        if own.is_empty() {
            return self.before_all();
        }
        if self.next_drawn.is_none() {
            let prefix = [&self.context[self.left_out()..], own].concat();
            self.next_drawn = Some(self.drawn(&prefix));
        }
        self.next_drawn.clone().unwrap_or_default()
    }

    /// What is drawn before the first row of a logical line, the `first` of its
    /// block or another. With a pending lead, or a prefix of the block's own for
    /// its first row, it is drawn for that row alone and not kept.
    fn before_first(&mut self, first: bool) -> Drawn {
        let own = self.wrapping.as_ref();
        let own = own.map_or(&[][..], |w| if first { &w.first } else { &w.next });
        if self.lead_pending() || first && !own.is_empty() {
            let own = own.to_vec();
            let prefix = [self.context_prefixes(true), own].concat();
            self.drawn(&prefix)
        } else if first {
            self.before_all()
        } else {
            self.before_next()
        }
    }

    /// A line without text at source offset `at`: a blank line between
    /// blocks. Indentation at its end is dropped, bars stay.
    pub fn blank(&mut self, block: &str, at: usize) {
        debug_assert!(self.open.is_none(), "a line is open");
        let mut prefix = self.context_prefixes(false);
        while prefix.last().is_some_and(|p| p.text.trim().is_empty()) {
            prefix.pop();
        }
        let before = self.drawn(&prefix);
        self.emit(block, &before, Vec::new(), at, at);
    }

    /// Show any pending lead on a line of its own: an item with no text.
    pub fn flush_lead(&mut self, block: &str, at: usize) {
        if self.lead_pending() {
            self.begin(block, at);
            self.end(at);
        }
    }

    /// Count the positions of the lines that follow from `pos`, which
    /// the store gives: the start of a piece of a long line, so that its
    /// rows' positions are not counted from the start of the line.
    pub fn set_position(&self, pos: Pos) {
        self.last_pos.set(Some((pos.offset, pos.line, pos.col)));
    }

    /// The layout width.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Change the layout width: wrapping that follows is at `width`.
    pub fn set_width(&mut self, width: usize) {
        self.width = width;
    }

    /// Wrap the lines of the blocks that follow at the layout width, with
    /// `first` at the start of the first line and `next` at the start of
    /// every other. Between lines only.
    pub fn set_wrap(&mut self, first: &[Prefix], next: &[Prefix]) {
        debug_assert!(self.open.is_none(), "a line is open");
        self.wrapping = Some(Wrapping {
            first: first.to_vec(),
            next: next.to_vec(),
            breaking: Breaking::Soft,
        });
        self.next_drawn = None;
    }

    /// Break the lines of the blocks that follow hard at the layout
    /// width, as [`Builder::set_hard_wrap`] does, with `first` at the
    /// start of each logical line and `next` at the start of its
    /// continuation lines (a hanging indent); with `wrap` off, a logical
    /// line is one line behind `first`. Between lines only; ended by
    /// [`Builder::clear_wrap`].
    pub fn set_hanging(&mut self, first: &[Prefix], next: &[Prefix], wrap: bool) {
        debug_assert!(self.open.is_none(), "a line is open");
        self.wrapping = Some(Wrapping {
            first: first.to_vec(),
            next: next.to_vec(),
            breaking: if wrap {
                Breaking::Hard
            } else {
                Breaking::Never
            },
        });
        self.next_drawn = None;
    }

    /// Stop wrapping: a logical line is one line, without prefixes.
    pub fn clear_wrap(&mut self) {
        debug_assert!(self.open.is_none(), "a line is open");
        self.wrapping = None;
    }

    /// Break the lines that follow hard at the layout width, at unit
    /// boundaries and keeping whitespace, as a code block's lines are
    /// (a source or text document's lines), while no wrapping is set.
    pub fn set_hard_wrap(&mut self, on: bool) {
        debug_assert!(self.open.is_none(), "a line is open");
        self.hard_wrap = on;
    }

    /// Start a line of `block` whose source starts at `start`.
    pub fn begin(&mut self, block: &str, start: usize) {
        self.begin_line(block, start, true);
    }

    fn begin_line(&mut self, block: &str, start: usize, first: bool) {
        debug_assert!(self.open.is_none(), "a line is already open");
        self.open = Some(Open {
            block: block.to_string(),
            start,
            first,
            items: Vec::new(),
            col: 0,
            last: String::new(),
        });
    }

    /// End the open line; its source ends at `end`.
    pub fn end(&mut self, end: usize) {
        let open = self.open.take().expect("a line is open");
        let (width, hard) = match &self.wrapping {
            Some(w) => match w.breaking {
                Breaking::Soft => (self.width, false),
                Breaking::Hard => (self.width, true),
                Breaking::Never => (usize::MAX, true),
            },
            None if self.hard_wrap => (self.width, true),
            None => (usize::MAX, false),
        };
        let first = self.before_first(open.first);
        let next = self.before_next();
        let widths = (first.width, next.width);
        let wrapped = if hard {
            hard_wrap_items(open.items, width, widths.0, widths.1)
        } else if width == usize::MAX {
            // Never broken: the one row the wrapper would give, whose
            // first item has the cells it has alone, without collecting
            // the line word by word.
            let mut items = open.items;
            if let Some(first) = items.first_mut() {
                first.width = first.alone;
            }
            vec![items]
        } else {
            wrap_items(open.items, width, widths.0, widths.1)
        };
        let starts: Vec<usize> = wrapped
            .iter()
            .enumerate()
            .map(|(i, line)| match line.first() {
                Some(item) if i > 0 => item.source.start,
                _ => open.start,
            })
            .collect();
        for (i, items) in wrapped.into_iter().enumerate() {
            let before = if i == 0 { &first } else { &next };
            let line_end = starts.get(i + 1).copied().unwrap_or(end);
            self.emit(&open.block, before, items, starts[i], line_end);
        }
    }

    /// End the open line at `end` and start the next line of the same
    /// block at `next`.
    pub fn break_line(&mut self, end: usize, next: usize) {
        let block = self.open.as_ref().expect("a line is open").block.clone();
        self.end(end);
        self.begin_line(&block, next, false);
    }

    /// Add one grapheme `g` that came from `source`, styled `class` and
    /// part of link `link`.
    pub fn push(
        &mut self,
        g: &str,
        source: std::ops::Range<usize>,
        class: &str,
        link: Option<&str>,
    ) {
        self.push_styled(g, source, class, link, None);
    }

    /// Like [`Builder::push`], for a grapheme of a span that has a
    /// `style` of its own (coloured input, P58).
    pub fn push_styled(
        &mut self,
        g: &str,
        source: std::ops::Range<usize>,
        class: &str,
        link: Option<&str>,
        style: Option<&SpanStyle>,
    ) {
        self.push_item(g, source, class, link, style, true);
    }

    /// Add one grapheme `g` that is shown but is no text of the source,
    /// styled `class` and part of link `link`, inside a line (the space
    /// after a key's colon in formatted data, the marks round an image's
    /// alt text): its cells map to no source offset. `at` is the source
    /// offset of what follows it, where a line it starts starts.
    pub fn push_unmapped(&mut self, g: &str, at: usize, class: &str, link: Option<&str>) {
        self.push_item(g, at..at, class, link, None, false);
    }

    fn push_item(
        &mut self,
        g: &str,
        source: std::ops::Range<usize>,
        class: &str,
        link: Option<&str>,
        style: Option<&SpanStyle>,
        mapped: bool,
    ) {
        if g == "\n" || g == "\r\n" {
            self.break_line(source.start, source.end);
            return;
        }
        let class = self.names.id(class);
        let link = link.map(|link| self.names.id(link));
        let style = style.map(|style| self.styles.id(style));
        let open = self.open.as_mut().expect("a line is open");
        // Every style run is drawn on its own, so a grapheme joins the one
        // before it only inside the run.
        if open
            .items
            .last()
            .is_some_and(|prev| (prev.class, prev.link, prev.style) != (class, link, style))
        {
            open.last.clear();
        }
        let unit = collect(g, open.col, &mut open.last, &self.options);
        open.items.push(Item {
            text: unit.text.into_owned(),
            width: unit.width,
            alone: unit.alone,
            source,
            class,
            link,
            style,
            mapped,
            measure: self.options.width,
            new_cluster: unit.new_cluster,
            picture: false,
        });
        open.col += unit.width;
    }

    /// Add the place of a picture `cols` columns wide, for the formula at
    /// `source`: one unit, that joins nothing beside it.
    pub fn push_picture(
        &mut self,
        cols: usize,
        source: std::ops::Range<usize>,
        class: &str,
        link: Option<&str>,
    ) {
        let class = self.names.id(class);
        let link = link.map(|link| self.names.id(link));
        let open = self.open.as_mut().expect("a line is open");
        open.last.clear();
        open.items.push(Item {
            text: " ".repeat(cols),
            width: cols,
            alone: cols,
            source,
            class,
            link,
            style: None,
            mapped: true,
            measure: self.options.width,
            new_cluster: true,
            picture: true,
        });
        open.col += cols;
    }

    /// The graphemes of `s` as `push` would add them to a new line, with
    /// the text and display width of each. `s` holds no line ending.
    pub fn cells(&self, s: &str) -> Vec<(String, usize)> {
        let (mut col, mut last) = (0, String::new());
        graphemes(s)
            .map(|g| {
                let (text, width) = shown(g, col, &mut last, &self.options);
                col += width;
                (text.into_owned(), width)
            })
            .collect()
    }

    /// The width of the context prefixes that are drawn on any line, the
    /// widest of the plain and the lead versions.
    pub fn context_width(&self) -> usize {
        let first = self.left_out();
        let plain: usize = self.prefix_width(&self.context[first..]);
        let led = self
            .lead
            .iter()
            .filter(|(at, _)| *at >= first)
            .map(|(at, lead)| {
                self.prefix_width(&self.context[first..*at])
                    + self.prefix_width(lead)
                    + self.prefix_width(&self.context[*at + 1..])
            })
            .max()
            .unwrap_or(0);
        plain.max(led)
    }

    /// Add a finished physical line: the context prefixes, then `runs`
    /// with their `units` (columns counted from the end of the prefix),
    /// whose source runs from `start` to `end`. The width of the prefix is
    /// returned.
    pub fn line(
        &mut self,
        block: &str,
        runs: Vec<Run>,
        units: Vec<Unit>,
        start: usize,
        end: usize,
    ) -> usize {
        debug_assert!(self.open.is_none(), "a line is open");
        let before = if self.lead_pending() {
            let prefix = self.context_prefixes(true);
            self.drawn(&prefix)
        } else {
            self.before_all()
        };
        self.lines.push(Line {
            runs: Runs::behind(before.runs, runs),
            source: self.range(start, end.max(start)),
            block: block.to_string(),
            row: None,
            picture: None,
            inline: Box::default(),
        });
        self.units.push(behind(before.width, units));
        before.width
    }

    /// Gives the last line the pictures `inline`, whose columns are counted
    /// from column `from` of it.
    pub fn place_pictures(&mut self, mut inline: Vec<InlinePicture>, from: usize) {
        for picture in &mut inline {
            picture.col += from;
        }
        if let Some(line) = self.lines.last_mut() {
            line.inline = inline.into_boxed_slice();
        }
    }

    /// Like [`Builder::line`], for a line of row `row` of a table.
    pub fn table_line(
        &mut self,
        block: &str,
        row: usize,
        runs: Vec<Run>,
        units: Vec<Unit>,
        start: usize,
        end: usize,
    ) -> usize {
        let from = self.line(block, runs, units, start, end);
        if let Some(line) = self.lines.last_mut() {
            line.row = Some(row);
        }
        from
    }

    /// Like [`Builder::line`], for row `row` of the room of the picture `of`:
    /// `blanks` are all of it, the first cell the blank one before the
    /// picture.
    pub fn picture_line(
        &mut self,
        of: &DrawnId,
        row: usize,
        blanks: Vec<Run>,
        unit: Unit,
        (start, end): (usize, usize),
    ) {
        self.line(&of.block, blanks, vec![unit], start, end);
        let first = self.units.last().and_then(|units| units.last());
        let col = first.map_or(0, |unit| unit.col) + 1;
        if let Some(line) = self.lines.last_mut() {
            let of = of.clone();
            line.picture = Some(PictureRow { of, col, row });
        }
    }

    /// `prefix` as it is drawn.
    fn drawn(&self, prefix: &[Prefix]) -> Drawn {
        let mut runs = Vec::with_capacity(prefix.len());
        let mut width = 0;
        for p in prefix {
            let text = sanitise(&p.text).into_owned();
            if text.is_empty() {
                continue;
            }
            width += width_of(&text, self.options.width);
            runs.push(Run {
                text,
                class: p.class.clone(),
                link: None,
                style: None,
            });
        }
        let runs = (!runs.is_empty()).then(|| Arc::new(runs));
        Drawn { runs, width }
    }

    fn prefix_width(&self, prefix: &[Prefix]) -> usize {
        prefix
            .iter()
            .map(|p| width_of(&sanitise(&p.text), self.options.width))
            .sum()
    }

    /// Add one physical line: what is drawn `before` it, then `items`, whose
    /// source runs from `start` to `end`.
    fn emit(&mut self, block: &str, before: &Drawn, items: Vec<Item>, start: usize, end: usize) {
        let mut runs: Vec<Run> = Vec::with_capacity(run_count(&items));
        // Few rows have more, as a stretch of plain text is one unit.
        let mut units = Vec::with_capacity(1 + items.len().min(2));
        let mut col = before.width;
        if col > 0 {
            units.push(Unit::single(0, col, None));
        }
        // The class, link and style of the last text run, by id.
        let mut last = None;
        let mut inline = Vec::new();
        for item in items {
            if item.picture {
                // A run of its own.
                last = None;
                inline.push(InlinePicture {
                    of: self.pictures.id_at(block, item.source.start),
                    col,
                    width: item.width,
                });
            }
            match runs.last_mut() {
                Some(run) if last == Some((item.class, item.link, item.style)) => {
                    run.text.push_str(&item.text)
                }
                _ => {
                    last = (!item.picture).then_some((item.class, item.link, item.style));
                    runs.push(Run {
                        text: item.text,
                        class: self.names.name(item.class).to_string(),
                        link: item.link.map(|link| self.names.name(link).to_string()),
                        style: item
                            .style
                            .map(|style| Box::new(self.styles.style(style).clone())),
                    })
                }
            }
            push_unit(
                &mut units,
                Unit::single(col, item.width, item.mapped.then_some(item.source)),
            );
            col += item.width;
        }
        self.lines.push(Line {
            runs: Runs::behind(before.runs.clone(), runs),
            source: self.range(start, end.max(start)),
            block: block.to_string(),
            row: None,
            picture: None,
            inline: inline.into_boxed_slice(),
        });
        self.units.push(units);
    }

    fn range(&self, start: usize, end: usize) -> Range {
        Range {
            start: self.pos(start),
            end: self.pos(end),
        }
    }

    /// The position of offset `o`, counted from the last one resolved
    /// when no line ends between the two.
    fn pos(&self, o: usize) -> Pos {
        let text = self.text.text();
        if let Some((from, line, col)) = self.last_pos.get()
            && from <= o
            && let Some(between) = text.get(from..o)
            && !between.contains(['\n', '\r'])
        {
            let col = col + between.chars().count();
            self.last_pos.set(Some((o, line, col)));
            return Pos {
                offset: o,
                line,
                col,
            };
        }
        let pos = self
            .text
            .offset_to_pos(o)
            .expect("layout offsets are character boundaries in the store");
        self.last_pos.set(Some((o, pos.line, pos.col)));
        pos
    }
}

/// The runs that a row of `items` has: one for each stretch of a class, a link
/// and a style, and one for each picture.
fn run_count(items: &[Item]) -> usize {
    let looks = |item: &Item| (item.class, item.link, item.style);
    let starts = |two: &&[Item]| {
        let is_picture = two.iter().any(|item| item.picture);
        is_picture || looks(&two[0]) != looks(&two[1])
    };
    usize::from(!items.is_empty()) + items.windows(2).filter(starts).count()
}

/// The units of a row: one for the `cells` cells of all that is drawn before
/// its text, if there are any, then `units`, whose columns are counted from
/// the end of it. The list has no more room than it needs.
fn behind(cells: usize, mut units: Vec<Unit>) -> Vec<Unit> {
    if cells == 0 {
        units.shrink_to_fit();
        return units;
    }
    let mut all = Vec::with_capacity(1 + units.len());
    all.push(Unit::single(0, cells, None));
    all.extend(units.into_iter().map(|unit| Unit {
        col: unit.col + cells,
        ..unit
    }));
    all
}

/// `cells` cells of `glyph`, as many glyphs as fit when it is wider than
/// one cell (ambiguous characters taken as wide), a space for a cell
/// left over.
pub(crate) fn fill(glyph: &str, cells: usize, options: pathlamp_text::WidthOptions) -> String {
    let each = width_of(glyph, options).max(1);
    let mut out = glyph.repeat(cells / each);
    out.push_str(&" ".repeat(cells % each));
    out
}

#[cfg(test)]
mod tests {
    //! A grapheme is measured as the join of the line's last grapheme and
    //! its text measures it (release 2, chopped-turn-cost): its width is
    //! what the join adds, its text is the sanitised grapheme, and the
    //! line's last grapheme becomes the join's last. The layout and the
    //! height pass share the rule, so comparing them cannot catch a wrong
    //! width; these properties compare with the join itself.

    use super::*;
    use crate::heights::{BlockHeight, chopped_measure};
    use pathlamp_text::{AmbiguousWidth, WidthOptions};
    use proptest::prelude::*;
    use std::cell::Cell;

    thread_local! {
        /// The graphemes [`shown`] was asked about on this thread: a
        /// count of work.
        pub(super) static SHOWN: Cell<usize> = const { Cell::new(0) };
    }

    /// Everything that is a unit of its own in a line (the `nasty` units
    /// of the layout's piece tests): tabs, wide, combining (also a lone
    /// mark), zero-width, emoji sequences, flags and runs of regional
    /// indicators, Hangul jamo, Indic conjuncts, a prepended mark,
    /// controls, escapes, bidi; and printable ASCII.
    const UNITS: &[&str] = &[
        "a",
        "~",
        " ",
        "\t",
        "  \t ",
        "é",
        "e\u{301}",
        "\u{301}",
        "a\u{301}\u{302}\u{303}",
        "\u{200b}",
        "日本",
        "😀",
        "👨\u{200d}👩\u{200d}👧",
        "🇸🇪",
        "🇸🇪🇳🇴🇩🇰",
        "🇸🇪🇳",
        "\u{1f1f8}",
        "👍🏽",
        "👩🏽\u{200d}💻",
        "\u{200d}",
        "\u{fe0f}",
        "\u{1100}\u{1161}\u{11a8}",
        "\u{1100}\u{1100}",
        "\u{1161}",
        "한국어",
        "क्ष",
        "स्\u{200d}त्र",
        "\u{94d}",
        "\u{600}1",
        "\u{600}",
        "\x1b[31m",
        "\x1b",
        "\x7f",
        "\0",
        "\u{85}",
        "\u{202e}",
        "\u{feff}",
        "\u{a1}",
    ];

    /// The text, the width and the new last grapheme of `g` at column
    /// `col` after the last grapheme `last`, as the join of the two
    /// measures them.
    fn joined(g: &str, col: usize, last: &str, options: &LayoutOptions) -> (String, usize, String) {
        // A tab is shown as the spaces up to its stop; like any grapheme
        // it adds what the row measures with it, since its first space
        // joins a prepended mark before it.
        let text = if g == "\t" {
            " ".repeat(next_tab_stop(col, options.tab_width) - col)
        } else {
            sanitise(g).into_owned()
        };
        let joined = format!("{last}{text}");
        let measure = |s: &str| width_of(s, options.width);
        let width = measure(&joined).saturating_sub(measure(last));
        let last = graphemes(&joined).last().unwrap_or_default().to_string();
        (text, width, last)
    }

    /// The (text, width, last) of each grapheme of `s` from column 0 of a
    /// new line, as the join measures them.
    fn joined_all(s: &str, options: &LayoutOptions) -> Vec<(String, usize, String)> {
        let (mut col, mut last) = (0, String::new());
        graphemes(s)
            .map(|g| {
                let (text, width, next) = joined(g, col, &last, options);
                col += width;
                last.clone_from(&next);
                (text, width, next)
            })
            .collect()
    }

    fn options() -> impl Strategy<Value = LayoutOptions> {
        (1usize..=8, any::<bool>()).prop_map(|(tab_width, wide)| LayoutOptions {
            tab_width,
            width: WidthOptions {
                ambiguous: if wide {
                    AmbiguousWidth::Wide
                } else {
                    AmbiguousWidth::Narrow
                },
            },
            ..LayoutOptions::default()
        })
    }

    fn unit() -> impl Strategy<Value = &'static str> {
        prop::sample::select(UNITS)
    }

    /// A line's last grapheme as the builder has it: none, or the last
    /// grapheme of a unit laid out from the start of a line.
    fn last() -> impl Strategy<Value = String> {
        (unit(), options(), any::<bool>()).prop_map(|(u, options, none)| {
            if none {
                String::new()
            } else {
                joined_all(u, &options)
                    .pop()
                    .map(|(_, _, last)| last)
                    .unwrap_or_default()
            }
        })
    }

    /// A grapheme as the source gives it: one of a unit.
    fn grapheme() -> impl Strategy<Value = String> {
        (unit(), any::<prop::sample::Index>()).prop_map(|(u, at)| {
            let all: Vec<&str> = graphemes(u).collect();
            at.get(&all).to_string()
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        /// `shown` of any grapheme after any last grapheme gives what the
        /// join gives.
        #[test]
        fn a_grapheme_is_shown_as_the_join_measures_it(
            g in grapheme(),
            last in last(),
            col in 0usize..20,
            options in options(),
        ) {
            let (text, width, next) = joined(&g, col, &last, &options);
            let mut buffer = last.clone();
            let (got, got_width) = shown(&g, col, &mut buffer, &options);
            prop_assert_eq!(got.as_ref(), text.as_str(), "{:?} after {:?}", g, last);
            prop_assert_eq!(got_width, width, "{:?} after {:?}", g, last);
            prop_assert_eq!(buffer, next, "{:?} after {:?}", g, last);
        }

        /// Each grapheme of a line of units pushed into the builder, on a
        /// line of its own or a table cell's, is an item whose text and
        /// width the join gives, and whose width alone is what it adds at
        /// column 0 of a new line.
        #[test]
        fn a_line_of_graphemes_is_pushed_as_the_join_measures_it(
            units in prop::collection::vec(unit(), 1..8),
            cell in any::<bool>(),
            options in options(),
        ) {
            let s = units.concat();
            let store = TextStore::from_bytes(s.as_bytes());
            let plain = Builder::new(&store, options.clone(), 80);
            let mut b = if cell { plain.scratch(80) } else { plain };
            b.begin("b0", 0);
            let mut at = 0;
            for g in graphemes(&s) {
                b.push(g, at..at + g.len(), "text", None);
                at += g.len();
            }
            let items = &b.open.as_ref().unwrap().items;
            let want = joined_all(&s, &options);
            prop_assert_eq!(items.len(), want.len());
            for ((item, (text, width, _)), g) in items.iter().zip(&want).zip(graphemes(&s)) {
                prop_assert_eq!(&item.text, text, "{:?} in {:?}", g, s);
                prop_assert_eq!(item.width, *width, "{:?} in {:?}", g, s);
                let alone = joined(g, 0, "", &options).1;
                prop_assert_eq!(item.alone, alone, "{:?} in {:?}", g, s);
            }
            let cells = b.cells(&s);
            let want: Vec<(String, usize)> =
                want.into_iter().map(|(text, width, _)| (text, width)).collect();
            prop_assert_eq!(cells, want, "{:?}", s);
        }
    }

    /// A logical line with no wrapping set and no hard wrap is the row
    /// the wrapper gives at an endless width: its whitespace kept at both
    /// ends, its tabs as wide as they are where they stand.
    #[test]
    fn a_line_never_broken_is_the_row_the_wrapper_gives() {
        let text = "  a\tb  e\u{301}\u{6f22} c \t ";
        let store = TextStore::from_bytes(text.as_bytes());
        for tab_width in [1, 4, 8] {
            for cell in [false, true] {
                let options = LayoutOptions {
                    tab_width,
                    ..LayoutOptions::default()
                };
                let made = |options: &LayoutOptions| {
                    let b = Builder::new(&store, options.clone(), 5);
                    let mut b = if cell { b.scratch(5) } else { b };
                    b.begin("b0", 0);
                    let mut at = 0;
                    for g in graphemes(text) {
                        b.push(g, at..at + g.len(), "text", None);
                        at += g.len();
                    }
                    b
                };
                let mut got = made(&options);
                got.end(text.len());
                let mut want = made(&options);
                let open = want.open.take().unwrap();
                let rows = wrap_items(open.items, usize::MAX, 0, 0);
                assert_eq!(rows.len(), 1);
                for items in rows {
                    want.emit(
                        &open.block,
                        &Drawn::default(),
                        items,
                        open.start,
                        text.len(),
                    );
                }
                assert_eq!(got.lines, want.lines, "tab width {tab_width}, cell {cell}");
                assert_eq!(got.units, want.units, "tab width {tab_width}, cell {cell}");
            }
        }
    }

    /// A chopped piece of the long line of the viewer's budget test
    /// (`long_line_budget.rs`): 16 KiB of a pattern with a wide character
    /// and a combining mark in every 64 bytes, cut at a character.
    fn chopped_piece() -> String {
        let pattern =
            "na\u{ef}ve caf\u{e9} \u{6f22}\u{5b57} e\u{301} the lazy dog jumps 0123456789 ";
        let mut piece = pattern.repeat(16 * 1024 / pattern.len() + 1);
        let mut end = 16 * 1024;
        while !piece.is_char_boundary(end) {
            end += 1;
        }
        piece.truncate(end);
        piece
    }

    /// The graphemes [`shown`] is asked about while `chopped_measure`
    /// measures `piece`.
    fn shown_while_measuring(piece: &str) -> usize {
        let options = LayoutOptions {
            wrap_lines: false,
            ..LayoutOptions::default()
        };
        SHOWN.with(|count| count.set(0));
        chopped_measure(piece, &options);
        SHOWN.with(Cell::get)
    }

    /// A chopped piece is counted from its bytes and `pathlamp-text`'s
    /// widths (release 2, sideways-reach-cost): the builder's rule is
    /// asked about no grapheme of a piece with no tab and nothing
    /// sanitised, and about only the stretch of the one tab in a piece
    /// with one.
    #[test]
    fn a_chopped_piece_asks_the_builder_only_about_the_stretch_of_its_tab() {
        let piece = chopped_piece();
        assert_eq!(shown_while_measuring(&piece), 0);
        let tabbed = piece.replacen("the lazy", "the\tlazy", 1);
        // The tab's stretch is the byte before it to the byte after it.
        assert_eq!(shown_while_measuring(&tabbed), graphemes("e\tl").count());
    }

    /// What `chopped_measure` gave before sideways-reach-cost, the
    /// oracle: every grapheme shown by the builder's rule, and the row
    /// so built measured again.
    fn chopped_oracle(text: &str, options: &LayoutOptions) -> BlockHeight {
        let mut row = String::with_capacity(text.len());
        let (mut col, mut last) = (0, String::new());
        for g in graphemes(text) {
            let (shows, width) = shown(g, col, &mut last, options);
            row.push_str(&shows);
            col += width;
        }
        BlockHeight {
            height: 1,
            first_text: (!row.is_empty()).then_some(0),
            heading_starts: Vec::new(),
            widest: width_of(&row, options.width),
        }
    }

    /// The width of a chopped piece `text` at `tab_width`, narrow.
    fn chopped_widest(text: &str, tab_width: usize) -> usize {
        let options = LayoutOptions {
            wrap_lines: false,
            tab_width,
            ..LayoutOptions::default()
        };
        chopped_measure(text, &options).widest
    }

    /// A prepended mark joins the space the tab is shown as, so the row
    /// drawn is one grapheme of two cells and the tab adds nothing of its
    /// own (found by the property on 2026-12-17): `chopped_measure` gave
    /// 3 where the row, measured as drawn, is 2.
    #[test]
    fn two_prepended_marks_and_a_tab_measure_as_the_row_drawn() {
        assert_eq!(chopped_widest("\u{600}\u{600}\t", 1), 2);
        assert_eq!(chopped_widest("\u{600}\u{600}\t", 4), 3);
        assert_eq!(chopped_widest("\u{600}\u{600}\t", 8), 7);
    }

    #[test]
    fn a_prepended_mark_before_a_tab_measures_as_the_row_drawn() {
        assert_eq!(chopped_widest("\u{600}\t", 1), 2);
        assert_eq!(chopped_widest("\u{600}\t", 4), 4);
        assert_eq!(chopped_widest("\u{600}\t", 8), 8);
    }

    /// The tab after the one a mark joins is shown at the column the
    /// builder is at, which is ahead of the row measured.
    #[test]
    fn a_tab_after_one_that_joined_a_mark_is_shown_at_the_builders_column() {
        for tab_width in [2, 3, 4, 8] {
            let options = LayoutOptions {
                wrap_lines: false,
                tab_width,
                ..LayoutOptions::default()
            };
            let text = "\u{600}\u{600}\tab\tcd\te";
            assert_eq!(
                chopped_measure(text, &options),
                chopped_oracle(text, &options),
                "tab width {tab_width}"
            );
        }
    }

    /// The property above reaches a tab after a prepended mark only by
    /// chance, so the case is pinned: the tab adds what the row measures
    /// with it, and the grapheme before it keeps what it joined.
    #[test]
    fn a_tab_after_a_prepended_mark_is_shown_as_the_join_measures_it() {
        for tab_width in 1..=8 {
            let options = LayoutOptions {
                tab_width,
                ..LayoutOptions::default()
            };
            for col in 0..20 {
                let (text, width, next) = joined("\t", col, "\u{600}", &options);
                let mut buffer = "\u{600}".to_string();
                let (got, got_width) = shown("\t", col, &mut buffer, &options);
                let context = format!("tab width {tab_width}, column {col}");
                assert_eq!(got.as_ref(), text, "{context}");
                assert_eq!(got_width, width, "{context}");
                assert_eq!(buffer, next, "{context}");
            }
        }
    }

    /// The rows the builder lays a line of `text` into at `width` (the
    /// whole line as one row when `width` is `usize::MAX`, as `end` does
    /// it), each as its items.
    fn rows_of(text: &str, options: &LayoutOptions, width: usize) -> Vec<Vec<Item>> {
        let store = TextStore::from_bytes(text.as_bytes());
        let mut b = Builder::new(&store, options.clone(), 80);
        b.begin("b0", 0);
        let mut at = 0;
        for g in graphemes(text) {
            b.push(g, at..at + g.len(), "text", None);
            at += g.len();
        }
        let mut items = b.open.take().unwrap().items;
        if width == usize::MAX {
            if let Some(first) = items.first_mut() {
                first.width = first.alone;
            }
            vec![items]
        } else {
            wrap_items(items, width, 0, 0)
        }
    }

    /// The widths of a row's items added up, and the row's text measured
    /// as drawn.
    fn row_sum_and_drawn(row: &[Item], options: &LayoutOptions) -> (usize, usize) {
        let text: String = row.iter().map(|item| item.text.as_str()).collect();
        (
            row.iter().map(|item| item.width).sum(),
            width_of(&text, options.width),
        )
    }

    /// The items the builder collects for a line of styled `pieces`
    /// (text, class).
    fn styled_items_of(pieces: &[(String, &'static str)], options: &LayoutOptions) -> Vec<Item> {
        let text: String = pieces.iter().map(|(t, _)| t.as_str()).collect();
        let store = TextStore::from_bytes(text.as_bytes());
        let mut b = Builder::new(&store, options.clone(), 80);
        b.begin("b0", 0);
        let mut at = 0;
        for (piece, class) in pieces {
            for g in graphemes(piece) {
                b.push(g, at..at + g.len(), class, None);
                at += g.len();
            }
        }
        b.open.take().unwrap().items
    }

    /// The rows the builder lays a line of styled `pieces` (text, class)
    /// into at `width`, as [`rows_of`] does for one class.
    fn styled_rows_of(
        pieces: &[(String, &'static str)],
        options: &LayoutOptions,
        width: usize,
    ) -> Vec<Vec<Item>> {
        let mut items = styled_items_of(pieces, options);
        if width == usize::MAX {
            if let Some(first) = items.first_mut() {
                first.width = first.alone;
            }
            vec![items]
        } else {
            wrap_items(items, width, 0, 0)
        }
    }

    /// The widths of a row's items added up, and the width the renderer
    /// draws: each style run (consecutive items of one class, link and
    /// style, as `emit` makes runs) on its own, measured alone, since
    /// the frame writes every run at its own position and ratatui puts
    /// every run's graphemes in cells of their own.
    fn row_sum_and_drawn_per_run(row: &[Item], options: &LayoutOptions) -> (usize, usize) {
        let mut drawn = 0;
        let mut run = String::new();
        let mut key = None;
        for item in row {
            let item_key = Some((item.class, item.link, item.style));
            if key != item_key {
                drawn += width_of(&run, options.width);
                run.clear();
                key = item_key;
            }
            run.push_str(&item.text);
        }
        drawn += width_of(&run, options.width);
        (row.iter().map(|item| item.width).sum(), drawn)
    }

    /// A mark at the start of a run does not join the run before it
    /// (join-within-run): `**\u{600}\u{600}**\tx` is drawn as a run of
    /// two cells and a run of the tab's two spaces and the `x`.
    #[test]
    fn a_prepended_mark_run_and_a_tab_run_add_up_to_the_runs_drawn() {
        let options = LayoutOptions {
            tab_width: 4,
            ..LayoutOptions::default()
        };
        let pieces = [
            ("\u{600}\u{600}".to_string(), "strong"),
            ("\tx".to_string(), "text"),
        ];
        let rows = styled_rows_of(&pieces, &options, usize::MAX);
        assert_eq!(rows.len(), 1);
        assert_eq!(row_sum_and_drawn_per_run(&rows[0], &options), (5, 5));
    }

    /// A prepended mark at the end of one run and a letter at the start
    /// of the next: two cells of the mark, one of the letter.
    #[test]
    fn a_sign_at_the_start_of_a_run_does_not_join_the_letter_before_it() {
        let options = LayoutOptions::default();
        // `世` then the vowel sign U+0B47 in the next run: joined, the two
        // are one cluster; drawn run by run, the sign has a cell of its own.
        let pieces = [
            ("世".to_string(), "strong"),
            ("\u{b47}x".to_string(), "text"),
        ];
        let rows = styled_rows_of(&pieces, &options, usize::MAX);
        let (sum, drawn) = row_sum_and_drawn_per_run(&rows[0], &options);
        assert_eq!(sum, drawn);
    }

    /// Pieces of a styled line: text units, each in one of three classes.
    fn styled_pieces() -> impl Strategy<Value = Vec<(String, &'static str)>> {
        prop::collection::vec(
            (
                prop_oneof![
                    3 => unit().prop_map(str::to_string),
                    2 => "[ -~]{1,6}",
                ],
                prop::sample::select(&["text", "strong", "emphasis"][..]),
            ),
            0..16,
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        /// For any styled line, the sum of the items' widths on each row,
        /// wrapped or not, is the width the renderer draws: the widths of
        /// the style runs, each measured alone.
        #[test]
        fn the_items_of_every_styled_row_add_up_to_the_runs_drawn(
            pieces in styled_pieces(),
            options in options(),
            width in prop_oneof![Just(usize::MAX), 1usize..40],
        ) {
            let pieces: Vec<(String, &'static str)> = pieces
                .into_iter()
                .map(|(t, c)| (t.chars().filter(|c| !matches!(c, '\r' | '\n')).collect(), c))
                .collect();
            for row in styled_rows_of(&pieces, &options, width) {
                let (sum, drawn) = row_sum_and_drawn_per_run(&row, &options);
                prop_assert_eq!(sum, drawn, "{:?} at {}", pieces, width);
            }
        }
    }

    /// A unit can add the cells it did where it was collected and yet join
    /// another grapheme: with the tab between them left out, the
    /// second indicator makes a flag with the first, so the third is not
    /// in that flag but starts the cluster the U+1933 joins. The word adds
    /// 3 cells and does not fit in the 2 left at width 4.
    #[test]
    fn a_unit_that_joins_another_grapheme_for_as_many_cells_is_followed_up() {
        let options = LayoutOptions {
            tab_width: 8,
            ..LayoutOptions::default()
        };
        let pieces = ["a\u{1f1f8}", "\t", "\u{1f1f8}", "\u{1f1f8}", "\u{1933}"]
            .map(|text| (text.to_string(), "text"));
        for width in 1..8 {
            for row in styled_rows_of(&pieces, &options, width) {
                let (sum, drawn) = row_sum_and_drawn_per_run(&row, &options);
                assert_eq!(sum, drawn, "{:?} at {width}", row_text(&row));
                assert!(drawn <= width.max(2), "{:?} at {width}", row_text(&row));
            }
        }
    }

    /// Pieces that join across their boundaries: mostly spacing and
    /// prepended marks, spaces and wide characters, in two classes, so
    /// that a piece often goes on the style run of the one before it.
    fn joining_pieces() -> impl Strategy<Value = Vec<(String, &'static str)>> {
        const JOINING: &[&str] = &[
            "a",
            "bc",
            " ",
            "a ",
            "\t",
            "\u{3000}",
            "\u{1933}",
            "\u{11D93}",
            "\u{1933}\u{11D93}",
            "\u{b47}",
            "\u{301}",
            "\u{200d}",
            "\u{600}",
            "\u{1f1f8}",
            "世",
            "😀",
        ];
        prop::collection::vec(
            (
                prop_oneof![
                    4 => prop::sample::select(JOINING).prop_map(str::to_string),
                    1 => unit().prop_map(str::to_string),
                ],
                prop_oneof![4 => Just("text"), 1 => Just("strong")],
            ),
            0..16,
        )
    }

    /// A row as its text, for a readable failure.
    fn row_text(row: &[Item]) -> String {
        row.iter().map(|item| item.text.as_str()).collect()
    }

    /// A cluster that joined the space before it (two spans of one class,
    /// so one style run) is a cell wider at the start of a row, and the
    /// word it starts is fitted with that cell (table-cell-width-per-run):
    /// the word is 3 cells, and was placed on a row of 2.
    #[test]
    fn a_word_that_joined_the_space_before_it_is_fitted_as_it_is_drawn() {
        let options = LayoutOptions::default();
        let pieces = [
            ("a ".to_string(), "strong"),
            ("\u{1933}\u{11D93}b".to_string(), "strong"),
        ];
        let rows = styled_rows_of(&pieces, &options, 2);
        let texts: Vec<String> = rows.iter().map(|row| row_text(row)).collect();
        assert_eq!(texts, ["a", "\u{1933}\u{11D93}", "b"]);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        /// No row is drawn wider than its width, broken softly or hard,
        /// except a row of one unit that is.
        #[test]
        fn no_row_is_wider_than_its_width_but_for_one_unit_that_is(
            pieces in joining_pieces(),
            options in options(),
            width in 1usize..12,
        ) {
            let items = styled_items_of(&pieces, &options);
            let soft = wrap_items(items.clone(), width, 0, 0);
            let hard = hard_wrap_items(items, width, 0, 0);
            for (how, rows) in [("soft", soft), ("hard", hard)] {
                for row in rows {
                    let (_, drawn) = row_sum_and_drawn_per_run(&row, &options);
                    let visible = row.iter().filter(|item| item.width > 0).count();
                    prop_assert!(
                        drawn <= width || visible == 1,
                        "{} row {:?} is {} cells at {}: {:?}",
                        how, row_text(&row), drawn, width, pieces
                    );
                }
            }
        }
    }

    /// The row drawn is the one truth (builder-prepend-tab): a prepended
    /// mark before a tab is a grapheme with the tab's first space, so the
    /// items' widths add up to one cell fewer than the tab's own width.
    #[test]
    fn the_items_of_a_row_add_up_to_the_row_drawn_for_a_mark_and_a_tab() {
        for (tab_width, drawn) in [(1, 2), (4, 3), (8, 7)] {
            let options = LayoutOptions {
                tab_width,
                ..LayoutOptions::default()
            };
            let rows = rows_of("\u{600}\u{600}\t", &options, usize::MAX);
            assert_eq!(rows.len(), 1);
            assert_eq!(
                row_sum_and_drawn(&rows[0], &options),
                (drawn, drawn),
                "tab width {tab_width}"
            );
        }
    }

    /// The chopped path (the line is one row) and the wrapped path (at a
    /// width the line fits in, so it stays one row) give a line the same
    /// widest row: `chopped_measure` and the builder's items agree, and
    /// both are the row as `width_of` measures it. Lines that do not fit
    /// are left out because wrapping then breaks them into rows with a
    /// widest of their own, which the chopped path does not have.
    #[test]
    fn the_chopped_and_wrapped_paths_agree_on_the_width_of_a_line_that_fits() {
        for tab_width in [1, 4, 8] {
            let options = LayoutOptions {
                tab_width,
                wrap_lines: false,
                ..LayoutOptions::default()
            };
            let text = "\u{600}\u{600}\tab";
            let rows = rows_of(text, &options, 1000);
            assert_eq!(rows.len(), 1);
            let (sum, drawn) = row_sum_and_drawn(&rows[0], &options);
            let chopped = chopped_measure(text, &options).widest;
            assert_eq!((sum, chopped), (drawn, drawn), "tab width {tab_width}");
        }
    }

    /// Units of a chopped piece beyond [`UNITS`]: line breaks and a lone
    /// carriage return, tag characters, a bidi isolate, ambiguous width.
    const MORE_UNITS: &[&str] = &["\r", "\r\n", "\n", "\u{e0041}", "\u{2067}", "\u{2460}"];

    fn piece_text() -> impl Strategy<Value = String> {
        prop::collection::vec(
            prop_oneof![
                3 => unit().prop_map(str::to_string),
                1 => prop::sample::select(MORE_UNITS).prop_map(str::to_string),
                2 => "[ -~]{1,12}",
            ],
            0..24,
        )
        .prop_map(|units| units.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        /// For any line, the sum of the items' widths on each row, wrapped
        /// (soft, at any width) or not, is the width of the row's text as
        /// `width_of` measures it.
        #[test]
        fn the_items_of_every_row_add_up_to_the_row_drawn(
            text in piece_text(),
            options in options(),
            width in prop_oneof![Just(usize::MAX), 1usize..40],
        ) {
            let text: String = text.chars().filter(|c| !matches!(c, '\r' | '\n')).collect();
            for row in rows_of(&text, &options, width) {
                let (sum, drawn) = row_sum_and_drawn(&row, &options);
                prop_assert_eq!(sum, drawn, "{:?} at {}", text, width);
            }
        }

        /// The chopped measure and the builder's one row (a line that is
        /// never wrapped) give the line the same width, which is the row
        /// as `width_of` measures it.
        #[test]
        fn the_chopped_measure_is_the_width_of_the_builders_one_row(
            text in piece_text(),
            options in options(),
        ) {
            let options = LayoutOptions { wrap_lines: false, ..options };
            let text: String = text.chars().filter(|c| !matches!(c, '\r' | '\n')).collect();
            let rows = rows_of(&text, &options, usize::MAX);
            let (sum, drawn) = row_sum_and_drawn(&rows[0], &options);
            let chopped = chopped_measure(&text, &options).widest;
            prop_assert_eq!(chopped, drawn, "{:?}", text);
            prop_assert_eq!(sum, chopped, "{:?}", text);
        }

        /// A chopped piece measures as it did when every grapheme was
        /// shown by the builder's rule and the row measured again, with
        /// any tab width and either ambiguous width.
        #[test]
        fn a_chopped_piece_measures_as_the_builder_shows_it(
            text in piece_text(),
            options in options(),
        ) {
            let options = LayoutOptions { wrap_lines: false, ..options };
            prop_assert_eq!(
                chopped_measure(&text, &options),
                chopped_oracle(&text, &options),
                "{:?}", text
            );
        }
    }

    /// A builder of 20 columns within five bars and an item, with the lines
    /// `lead`, `b` and `c` of a block, and a blank one.
    fn in_containers(lead: &[&str], keep: bool) -> Vec<String> {
        let store = pathlamp_text::TextStore::from_bytes(b"abc");
        let mut b = Builder::new(&store, LayoutOptions::default(), 20);
        let prefix = |text: &str| Prefix {
            text: text.to_string(),
            class: "prefix".to_string(),
        };
        for _ in 0..5 {
            b.push_context(prefix("| "));
        }
        b.push_context(prefix("    "));
        b.set_lead(lead.iter().map(|text| prefix(text)).collect());
        if keep {
            b.keep_innermost();
        }
        let width = b.context_width();
        assert!(width <= 12, "{width}");
        b.set_wrap(&[], &[]);
        b.begin("b1", 0);
        for (at, g) in ["a", "\n", "b", "\n", "c"].into_iter().enumerate() {
            b.push(g, at.min(3)..(at + 1).min(3), "text", None);
        }
        b.end(3);
        b.clear_wrap();
        b.pop_context();
        b.blank("b1", 3);
        let text = |line: &Line| line.runs.iter().map(|run| run.text.as_str()).collect();
        b.lines.iter().map(text).collect()
    }

    /// 14 cells are 2 too many.
    #[test]
    fn as_many_of_the_outermost_prefixes_are_left_out_as_it_takes() {
        let bars = "| ".repeat(4);
        let rows = ["  * a", "    b", "    c"].map(|row| format!("{bars}{row}"));
        let blank = "| ".repeat(5);
        let expected = [&rows[..], &[blank]].concat();
        assert_eq!(in_containers(&["  * "], false), expected);
        assert_eq!(in_containers(&["  * "], true), expected);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        /// Whatever containers are entered and left between them, the rows of
        /// a builder are those of one that keeps no prefixes from row to row.
        #[test]
        fn prefixes_that_are_kept_are_those_of_the_containers(
            steps in prop::collection::vec((0..11usize, 0..4usize), 1..40),
            width in 3..40usize,
        ) {
            let store = TextStore::from_bytes(b"abcdef");
            let built = |forget: bool| {
                let mut b = Builder::new(&store, LayoutOptions::default(), width);
                let prefix = |text: &str| Prefix {
                    text: text.to_string(),
                    class: format!("prefix.{}", text.len()),
                };
                for &(step, n) in &steps {
                    if forget {
                        b.forget_drawn();
                    }
                    let one = prefix(["", "| ", "   ", "1. "][n]);
                    match step {
                        0 | 1 => b.push_context(one),
                        2 => b.pop_context(),
                        3 if !b.context.is_empty() => b.set_lead(vec![one, prefix("[x] ")]),
                        4 => b.keep_innermost(),
                        5 => b.set_wrap(&[prefix("# ")], &[one]),
                        6 => b.set_hanging(&[], &[one], n > 1),
                        7 => b.clear_wrap(),
                        8 => b.blank("b1", n),
                        9 => {
                            b.line("b1", Vec::new(), vec![Unit::stretch(0, n..n + 1)], n, n + 1);
                        }
                        _ => {
                            b.begin("b1", 0);
                            for (at, g) in ["a", "b", "\n", "c", "d", "e"].into_iter().enumerate() {
                                if forget {
                                    b.forget_drawn();
                                }
                                b.push(g, at..at + 1, "text", None);
                            }
                            b.end(6);
                        }
                    }
                }
                (b.lines, b.units)
            };
            prop_assert_eq!(built(false), built(true));
        }
    }

    /// The first row alone has a wider one, and the others leave out as much.
    #[test]
    fn all_rows_leave_out_what_the_widest_lead_takes() {
        let bars = "| ".repeat(2);
        let rows = ["  * [x]a", "    b", "    c"].map(|row| format!("{bars}{row}"));
        assert_eq!(in_containers(&["  * ", "[x]"], false)[..3], rows[..]);
    }

    /// Of 3 columns 2 are for what is around the text.
    #[test]
    fn the_innermost_prefix_can_be_kept() {
        let store = pathlamp_text::TextStore::from_bytes(b"");
        let mut b = Builder::new(&store, LayoutOptions::default(), 3);
        for text in ["| ", "[x] "] {
            let class = "prefix".to_string();
            b.push_context(Prefix {
                text: text.to_string(),
                class,
            });
        }
        assert_eq!(b.context_width(), 0);
        b.keep_innermost();
        assert_eq!(b.context_width(), 4);
    }
}
