//! Building lines unit by unit.
//!
//! Every block module emits its text through a [`Builder`], one grapheme
//! at a time with the source range it came from. The builder is the one
//! place where text becomes run text, so it is where sanitising, tab
//! expansion and display width are applied:
//!
//! * a grapheme is sanitised with [`codeless_text::sanitise`], so no raw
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

use crate::map::Unit;
use crate::{BlockId, LayoutOptions, Line, Run};
use codeless_text::{Range, TextStore, graphemes, next_tab_stop, sanitise, width_of};

/// A line being built.
struct Open {
    block: BlockId,
    start: usize,
    runs: Vec<Run>,
    units: Vec<Unit>,
    col: usize,
    /// The line's last grapheme so far.
    last: String,
}

/// Collects the lines of one or more blocks and their units.
pub(crate) struct Builder<'a> {
    text: &'a TextStore,
    options: LayoutOptions,
    pub lines: Vec<Line>,
    pub units: Vec<Vec<Unit>>,
    open: Option<Open>,
}

impl<'a> Builder<'a> {
    pub fn new(text: &'a TextStore, options: LayoutOptions) -> Self {
        Builder {
            text,
            options,
            lines: Vec::new(),
            units: Vec::new(),
            open: None,
        }
    }

    /// Start a line of `block` whose source starts at `start`.
    pub fn begin(&mut self, block: &str, start: usize) {
        debug_assert!(self.open.is_none(), "a line is already open");
        self.open = Some(Open {
            block: block.to_string(),
            start,
            runs: Vec::new(),
            units: Vec::new(),
            col: 0,
            last: String::new(),
        });
    }

    /// End the open line; its source ends at `end`.
    pub fn end(&mut self, end: usize) {
        let open = self.open.take().expect("a line is open");
        self.lines.push(Line {
            runs: open.runs,
            source: self.range(open.start, end.max(open.start)),
            block: open.block,
        });
        self.units.push(open.units);
    }

    /// End the open line at `end` and start the next line of the same
    /// block at `next`.
    pub fn break_line(&mut self, end: usize, next: usize) {
        let block = self.open.as_ref().expect("a line is open").block.clone();
        self.end(end);
        self.begin(&block, next);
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
        let open = self.open.as_mut().expect("a line is open");
        let (text, width) = if g == "\t" {
            let width = next_tab_stop(open.col, self.options.tab_width) - open.col;
            open.last = " ".to_string();
            (" ".repeat(width), width)
        } else {
            let text = sanitise(g).into_owned();
            let joined = format!("{}{text}", open.last);
            let measure = |s: &str| width_of(s, self.options.width);
            let width = measure(&joined).saturating_sub(measure(&open.last));
            open.last = graphemes(&joined).last().unwrap_or_default().to_string();
            (text, width)
        };
        match open.runs.last_mut() {
            Some(run) if run.class == class && run.link.as_deref() == link => {
                run.text.push_str(&text)
            }
            _ => open.runs.push(Run {
                text,
                class: class.to_string(),
                link: link.map(str::to_string),
            }),
        }
        open.units.push(Unit {
            col: open.col,
            width,
            source,
        });
        open.col += width;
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
