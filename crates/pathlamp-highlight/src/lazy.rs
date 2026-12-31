//! Lazy highlighting: line-by-line highlighting of one text that can
//! start at any line, by resuming from a cache of parse states, and the
//! order to highlight a text's chunks in so the lines a reader sees
//! come first.
//!
//! A stateful highlighter (syntect) carries state from line to line, so
//! highlighting line `n` correctly needs the state before it, which
//! from cold means parsing every line before it. [`Checkpointed`] keeps
//! the state at every [`CHECKPOINT_INTERVAL`]th line it passes, so a
//! later request resumes from the nearest checkpoint at or before it
//! and replays fewer than `CHECKPOINT_INTERVAL` lines.

use std::ops::Range;

use crate::{Highlighter, LanguageId, SymbolSpan, TokenSpan};

/// How many lines apart parse states are cached: every 500 lines.
/// A request replays at most this many lines once the checkpoints
/// before it are known; a state is cheap next to 500 parsed lines.
pub const CHECKPOINT_INTERVAL: usize = 500;

/// What one line of a text has: its spans and its symbols, relative to
/// the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightedLine {
    pub spans: Vec<TokenSpan>,
    pub symbols: Vec<SymbolSpan>,
}

/// Line-by-line highlighting of one text in one language, with the
/// parse state cached every `interval` lines. Lines are 0-based.
pub struct Checkpointed<S> {
    language: LanguageId,
    interval: usize,
    /// `states[k]` is the state before line `(k + 1) * interval`.
    states: Vec<S>,
    /// Lines highlighted only to reach a requested line.
    replayed: usize,
}

impl<S: Clone> Checkpointed<S> {
    /// A cache with a checkpoint every [`CHECKPOINT_INTERVAL`] lines.
    pub fn new(language: LanguageId) -> Self {
        Self::with_interval(language, CHECKPOINT_INTERVAL)
    }

    /// A cache with a checkpoint every `interval` lines (at least one).
    pub fn with_interval(language: LanguageId, interval: usize) -> Self {
        Checkpointed {
            language,
            interval: interval.max(1),
            states: Vec::new(),
            replayed: 0,
        }
    }

    /// The lines between checkpoints.
    pub fn interval(&self) -> usize {
        self.interval
    }

    /// How many checkpoints are known, after line 0.
    pub fn checkpoints(&self) -> usize {
        self.states.len()
    }

    /// How many lines have been highlighted only to reach the state a
    /// requested line needs, over the life of the cache.
    pub fn replayed(&self) -> usize {
        self.replayed
    }

    /// Goes over one interval of the lines above `line`, up to the
    /// next checkpoint, and keeps its state; `false` when there is
    /// none to make at or before `line`, so that a request from there
    /// replays fewer lines than an interval. A caller that may have to
    /// stop asks this first, and whether to go on between the calls.
    pub fn approach<H: Highlighter<State = S>>(
        &mut self,
        highlighter: &H,
        lines: &[&str],
        line: usize,
    ) -> bool {
        let next = (self.states.len() + 1) * self.interval;
        if next > line.min(lines.len()) {
            return false;
        }
        self.go_over(highlighter, lines, self.states.len(), next, |_, _| {});
        self.replayed += self.interval;
        true
    }

    /// Highlights `lines[range]` (clamped to the lines there are),
    /// resuming from the nearest known checkpoint at or before
    /// `range.start`: one list of spans per line, relative to the line.
    /// Each line is passed to the highlighter without its line ending.
    pub fn highlight<H: Highlighter<State = S>>(
        &mut self,
        highlighter: &H,
        lines: &[&str],
        range: Range<usize>,
    ) -> Vec<Vec<TokenSpan>> {
        self.highlight_lines(highlighter, lines, range)
            .into_iter()
            .map(|line| line.spans)
            .collect()
    }

    /// As [`Checkpointed::highlight`], with the symbols of each line
    /// beside its spans. A name never crosses a line, so the symbols
    /// are those of the text highlighted whole.
    pub fn highlight_lines<H: Highlighter<State = S>>(
        &mut self,
        highlighter: &H,
        lines: &[&str],
        range: Range<usize>,
    ) -> Vec<HighlightedLine> {
        let end = range.end.min(lines.len());
        if range.start >= end {
            return Vec::new();
        }
        let known = (range.start / self.interval).min(self.states.len());
        let mut out = Vec::with_capacity(end - range.start);
        self.replayed += range.start - known * self.interval;
        self.go_over(highlighter, lines, known, end, |at, line| {
            if at >= range.start {
                out.push(line);
            }
        });
        out
    }

    /// Highlights the lines from the checkpoint `known`, 0 for the
    /// start of the text, to `end`, keeping the states that are new at
    /// the checkpoints passed, and hands each line to `take`.
    fn go_over<H: Highlighter<State = S>>(
        &mut self,
        highlighter: &H,
        lines: &[&str],
        known: usize,
        end: usize,
        mut take: impl FnMut(usize, HighlightedLine),
    ) {
        let mut state = known.checked_sub(1).map(|k| self.states[k].clone());
        for (at, line) in lines
            .iter()
            .enumerate()
            .take(end)
            .skip(known * self.interval)
        {
            let highlighted = highlighter.highlight(self.language, line, state.as_ref());
            take(
                at,
                HighlightedLine {
                    spans: highlighted.spans,
                    symbols: highlighted.symbols,
                },
            );
            let next = at + 1;
            if next.is_multiple_of(self.interval) && next / self.interval == self.states.len() + 1 {
                self.states.push(highlighted.state.clone());
            }
            state = Some(highlighted.state);
        }
    }
}

/// The chunks of a text of `line_count` lines: from one checkpoint to
/// the next, `interval` lines each but the last.
pub fn chunk_lines(line_count: usize, interval: usize) -> Vec<Range<usize>> {
    let interval = interval.max(1);
    (0..line_count)
        .step_by(interval)
        .map(|start| start..(start + interval).min(line_count))
        .collect()
}

/// The order to highlight `chunks` in: those overlapping `viewport`
/// first, then by their distance from it, the earlier of two equally
/// near first. Without a viewport, in the order given. Indices into
/// `chunks`.
pub fn viewport_order(chunks: &[Range<usize>], viewport: Option<&Range<usize>>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..chunks.len()).collect();
    if let Some(viewport) = viewport {
        order.sort_by_key(|&i| (distance(&chunks[i], viewport), i));
    }
    order
}

/// Lines between `chunk` and `viewport`; 0 when they overlap.
fn distance(chunk: &Range<usize>, viewport: &Range<usize>) -> usize {
    if chunk.end <= viewport.start {
        viewport.start - chunk.end + 1
    } else if viewport.end <= chunk.start {
        chunk.start - viewport.end + 1
    } else {
        0
    }
}
