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
//! Consecutive units with the same class and link share one run.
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
//! own class, is counted in the width, and is one unit whose source is
//! `None`: its cells map to no source offset. Tabs are expanded by column
//! from the start of the text, after the prefix.

use crate::oracle::map::Unit;
use crate::oracle::wrap::{Item, wrap_items};
use crate::oracle::{BlockId, CodeLayout, Glyphs, LayoutOptions, Line, Run, TableLayout};
use pathlamp_text::{Range, TextStore, graphemes, joins, next_tab_stop, sanitise, width_of};

/// Whether the grapheme `g`, shown as `text`, starts a cluster of its own
/// after the grapheme `last`: it does not join it.
fn last_is_apart(g: &str, text: &str, last: &str) -> bool {
    last.is_empty() || (text == g || g == "\t") && !joins(last, text)
}

/// Text at the start of a wrapped line that is not from the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prefix {
    pub text: String,
    pub class: String,
}

/// The prefixes of the block being laid out.
struct Wrapping {
    first: Vec<Prefix>,
    next: Vec<Prefix>,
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
    options: LayoutOptions,
    width: usize,
    wrapping: Option<Wrapping>,
    glyphs: Glyphs,
    /// Prefixes of the enclosing containers, outermost first.
    context: Vec<Prefix>,
    /// Replacements of context entries (by index) for the next line.
    lead: Vec<(usize, Vec<Prefix>)>,
    /// Lists enclosing the block being laid out.
    pub list_depth: usize,
    pub lines: Vec<Line>,
    pub units: Vec<Vec<Unit>>,
    pub tables: Vec<TableLayout>,
    pub code_blocks: Vec<CodeLayout>,
    open: Option<Open>,
}

impl<'a> Builder<'a> {
    /// A builder that wraps at `width` where wrapping is set.
    pub fn new(text: &'a TextStore, options: LayoutOptions, width: usize) -> Self {
        Builder {
            text,
            options,
            width,
            wrapping: None,
            glyphs: Glyphs::Unicode,
            context: Vec::new(),
            lead: Vec::new(),
            list_depth: 0,
            lines: Vec::new(),
            units: Vec::new(),
            tables: Vec::new(),
            code_blocks: Vec::new(),
            open: None,
        }
    }

    /// An empty builder over the same text, options and glyph set, of
    /// layout width `width` and without containers: for laying out a
    /// piece of a line (a table cell) on its own. The piece is measured
    /// from an empty line: each style run is drawn on its own, so a cell
    /// does not join the padding before it.
    pub fn scratch(&self, width: usize) -> Builder<'a> {
        let mut b = Builder::new(self.text, self.options.clone(), width);
        b.glyphs = self.glyphs;
        b
    }

    /// The mode the options give the block `id`, if any.
    pub fn block_mode(&self, id: &str) -> Option<crate::oracle::BlockMode> {
        self.options.block_modes.get(id).copied()
    }

    /// Whether a soft break is laid out as a space
    /// ([`crate::oracle::LayoutOptions::join_lines`]).
    pub fn joins_lines(&self) -> bool {
        self.options.join_lines
    }

    /// Whether a framed code block has a line-number gutter
    /// ([`crate::oracle::LayoutOptions::code_line_numbers`]).
    pub fn numbers_code(&self) -> bool {
        self.options.code_line_numbers
    }

    /// The glyph set markers, bars and frames are drawn with.
    pub fn set_glyphs(&mut self, glyphs: Glyphs) {
        self.glyphs = glyphs;
    }

    pub fn glyphs(&self) -> Glyphs {
        self.glyphs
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
    }

    pub fn pop_context(&mut self) {
        self.context.pop();
        let depth = self.context.len();
        self.lead.retain(|(i, _)| *i < depth);
    }

    /// On the next physical line, show `lead` in place of the innermost
    /// context entry.
    pub fn set_lead(&mut self, lead: Vec<Prefix>) {
        let at = self.context.len().checked_sub(1).expect("a context entry");
        self.lead.push((at, lead));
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
        for (i, p) in self.context.iter().enumerate() {
            match leads.iter().find(|(at, _)| *at == i) {
                Some((_, l)) => out.extend(l.iter().cloned()),
                None => out.push(p.clone()),
            }
        }
        out
    }

    /// A line without text at source offset `at`: a blank line between
    /// blocks. Indentation at its end is dropped, bars stay.
    pub fn blank(&mut self, block: &str, at: usize) {
        debug_assert!(self.open.is_none(), "a line is open");
        let mut prefix = self.context_prefixes(false);
        while prefix.last().is_some_and(|p| p.text.trim().is_empty()) {
            prefix.pop();
        }
        self.emit(block, &prefix, Vec::new(), at, at);
    }

    /// Show any pending lead on a line of its own: an item with no text.
    pub fn flush_lead(&mut self, block: &str, at: usize) {
        if self.lead_pending() {
            self.begin(block, at);
            self.end(at);
        }
    }

    /// The layout width.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Wrap the lines of the blocks that follow at the layout width, with
    /// `first` at the start of the first line and `next` at the start of
    /// every other. Between lines only.
    pub fn set_wrap(&mut self, first: &[Prefix], next: &[Prefix]) {
        debug_assert!(self.open.is_none(), "a line is open");
        self.wrapping = Some(Wrapping {
            first: first.to_vec(),
            next: next.to_vec(),
        });
    }

    /// Stop wrapping: a logical line is one line, without prefixes.
    pub fn clear_wrap(&mut self) {
        debug_assert!(self.open.is_none(), "a line is open");
        self.wrapping = None;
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
        let (width, first, next) = match &self.wrapping {
            Some(w) => (self.width, w.first.clone(), w.next.clone()),
            None => (usize::MAX, Vec::new(), Vec::new()),
        };
        let first = if open.first { first } else { next.clone() };
        let with = |mut base: Vec<Prefix>, own: Vec<Prefix>| {
            base.extend(own);
            base
        };
        let first = with(self.context_prefixes(true), first);
        let next = with(self.context_prefixes(false), next);
        let widths = (self.prefix_width(&first), self.prefix_width(&next));
        let wrapped = wrap_items(open.items, width, widths.0, widths.1);
        let starts: Vec<usize> = wrapped
            .iter()
            .enumerate()
            .map(|(i, line)| match line.first() {
                Some(item) if i > 0 => item.source.start,
                _ => open.start,
            })
            .collect();
        for (i, items) in wrapped.into_iter().enumerate() {
            let prefix = if i == 0 { &first } else { &next };
            let line_end = starts.get(i + 1).copied().unwrap_or(end);
            self.emit(&open.block, prefix, items, starts[i], line_end);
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
        if g == "\n" || g == "\r\n" {
            self.break_line(source.start, source.end);
            return;
        }
        // Every style run is drawn on its own, so a grapheme joins the one
        // before it only inside the run.
        let open = self.open.as_mut().expect("a line is open");
        if open
            .items
            .last()
            .is_some_and(|prev| (prev.class.as_str(), prev.link.as_deref()) != (class, link))
        {
            open.last.clear();
        }
        let (col, last) = (open.col, open.last.clone());
        let (text, width, next) = self.measure(g, col, &last);
        // Whether it starts a grapheme cluster of its own.
        let new_cluster = last_is_apart(g, &text, &last);
        let alone = self.measure(g, 0, "").1;
        let open = self.open.as_mut().expect("a line is open");
        open.last = next;
        open.items.push(Item {
            text,
            width,
            alone,
            measure: self.options.width,
            new_cluster,
            source,
            class: class.to_string(),
            link: link.map(str::to_string),
            mapped: true,
        });
        open.col += width;
    }

    /// Add one grapheme that is shown but is no source.
    pub fn push_added(&mut self, g: &str, at: usize, class: &str, link: Option<&str>) {
        self.push(g, at..at, class, link);
        let open = self.open.as_mut().expect("a line is open");
        open.items.last_mut().expect("just added").mapped = false;
    }

    /// The text and display width `g` adds at column `col` of a line
    /// whose last grapheme so far is `last`, and the new last grapheme.
    fn measure(&self, g: &str, col: usize, last: &str) -> (String, usize, String) {
        // A tab is shown as its spaces, which join the grapheme before
        // as any text does.
        let text = if g == "\t" {
            " ".repeat(next_tab_stop(col, self.options.tab_width) - col)
        } else {
            sanitise(g).into_owned()
        };
        let joined = format!("{last}{text}");
        let measure = |s: &str| width_of(s, self.options.width);
        let width = measure(&joined).saturating_sub(measure(last));
        let last = graphemes(&joined).last().unwrap_or_default().to_string();
        (text, width, last)
    }

    /// How text is measured.
    pub fn width_options(&self) -> pathlamp_text::WidthOptions {
        self.options.width
    }

    /// The graphemes of `s` as `push` would add them to a new line, with
    /// the text and display width of each. `s` holds no line ending.
    pub fn cells(&self, s: &str) -> Vec<(String, usize)> {
        let (mut col, mut last) = (0, String::new());
        graphemes(s)
            .map(|g| {
                let (text, width, next) = self.measure(g, col, &last);
                col += width;
                last = next;
                (text, width)
            })
            .collect()
    }

    /// The width of the context prefixes on any line, the widest of the
    /// plain and the lead versions.
    pub fn context_width(&self) -> usize {
        let plain: usize = self.prefix_width(&self.context);
        let led = self
            .lead
            .iter()
            .map(|(at, lead)| {
                self.prefix_width(&self.context[..*at])
                    + self.prefix_width(lead)
                    + self.prefix_width(&self.context[*at + 1..])
            })
            .max()
            .unwrap_or(0);
        plain.max(led)
    }

    /// Add a finished physical line: the context prefixes, then `runs`
    /// with their `units` (columns counted from the end of the prefix),
    /// whose source runs from `start` to `end`.
    pub fn line(
        &mut self,
        block: &str,
        mut runs: Vec<Run>,
        units: Vec<Unit>,
        start: usize,
        end: usize,
    ) {
        debug_assert!(self.open.is_none(), "a line is open");
        let prefix = self.context_prefixes(true);
        let (mut all_runs, mut all_units, offset) = self.prefix_parts(&prefix);
        all_runs.append(&mut runs);
        all_units.extend(units.into_iter().map(|u| Unit {
            col: u.col + offset,
            ..u
        }));
        self.lines.push(Line {
            runs: all_runs,
            source: self.range(start, end.max(start)),
            block: block.to_string(),
            row: None,
        });
        self.units.push(all_units);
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
    ) {
        self.line(block, runs, units, start, end);
        if let Some(line) = self.lines.last_mut() {
            line.row = Some(row);
        }
    }

    /// The runs and units of `prefix`, and its width.
    fn prefix_parts(&self, prefix: &[Prefix]) -> (Vec<Run>, Vec<Unit>, usize) {
        let mut runs = Vec::new();
        let mut units = Vec::new();
        let mut col = 0;
        for p in prefix {
            let text = sanitise(&p.text).into_owned();
            let width = width_of(&text, self.options.width);
            if text.is_empty() {
                continue;
            }
            runs.push(Run {
                text,
                class: p.class.clone(),
                link: None,
            });
            units.push(Unit {
                col,
                width,
                source: None,
            });
            col += width;
        }
        (runs, units, col)
    }

    fn prefix_width(&self, prefix: &[Prefix]) -> usize {
        prefix
            .iter()
            .map(|p| width_of(&sanitise(&p.text), self.options.width))
            .sum()
    }

    /// Add one physical line: `prefix`, then `items`, whose source runs
    /// from `start` to `end`.
    fn emit(&mut self, block: &str, prefix: &[Prefix], items: Vec<Item>, start: usize, end: usize) {
        let (mut runs, mut units, mut col) = self.prefix_parts(prefix);
        let text_start = runs.len();
        for item in items {
            let mergeable = runs.len() > text_start;
            match runs.last_mut() {
                Some(run) if mergeable && run.class == item.class && run.link == item.link => {
                    run.text.push_str(&item.text)
                }
                _ => runs.push(Run {
                    text: item.text,
                    class: item.class,
                    link: item.link,
                }),
            }
            units.push(Unit {
                col,
                width: item.width,
                source: item.mapped.then_some(item.source),
            });
            col += item.width;
        }
        self.lines.push(Line {
            runs,
            source: self.range(start, end.max(start)),
            block: block.to_string(),
            row: None,
        });
        self.units.push(units);
    }

    fn range(&self, start: usize, end: usize) -> Range {
        let pos = |o| {
            self.text
                .offset_to_pos(o)
                .expect("layout offsets are character boundaries in the store")
        };
        Range {
            start: pos(start),
            end: pos(end),
        }
    }
}
