use std::ops::Range;

use crate::Kind;
use crate::json::{Tok, is_white_space, tokens, validate};
use crate::xml::{self, LineStart};

/// Why a text is not valid data: the byte offset of the first offending
/// byte and a message in our own words (it never quotes the text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stopped {
    pub offset: usize,
    pub message: String,
}

/// What a piece is, for colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Key,
    String,
    Number,
    Constant,
    Punctuation,
    Plain,
    /// An XML tag's name, a processing instruction or a DOCTYPE.
    Tag,
    /// An XML attribute's name.
    Attribute,
    /// An XML comment.
    Comment,
    /// XML text, references and CDATA sections included.
    Text,
}

/// A range of the text and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub range: Range<usize>,
    pub class: Class,
    pub space_before: bool,
}

/// One row of the formatted view; never spans two source lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub depth: usize,
    pub pieces: Vec<Piece>,
    pub broken: bool,
}

/// The result of one pass over a whole text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    kind: Kind,
    /// The depth at which each line starts, line 1 first. Empty for JSON
    /// Lines, where every line starts at depth 0.
    depths: Vec<u32>,
    /// XML: the state of the document where each line starts, line 1
    /// first. Empty for JSON and JSON Lines.
    starts: Vec<LineStart>,
    /// XML: the elements kept as written, outermost only, in order.
    kept: Vec<Range<usize>>,
    longest_split_line: usize,
}

/// One pass over the whole text: is it valid, and at what depth does
/// each line start.
///
/// JSON Lines never fails (a line that is not one value is shown as it
/// is) and stores nothing per line.
pub fn plan(text: &str, kind: Kind) -> Result<Plan, Stopped> {
    let mut depths = Vec::new();
    let mut starts = Vec::new();
    let mut kept = Vec::new();
    match kind {
        Kind::Json => validate(text, true, Some(&mut depths))?,
        Kind::Xml => {
            kept = xml::validate(text)?;
            starts = xml::line_starts(text, &kept, line_ranges(text));
        }
        Kind::JsonLines => {}
    }
    let mut plan = Plan {
        kind,
        depths,
        starts,
        kept,
        longest_split_line: 0,
    };
    let mut longest = 0;
    for (i, range) in line_ranges(text).enumerate() {
        if range.len() > longest && plan.row_count(text, i + 1, range.clone()) >= 2 {
            longest = range.len();
        }
    }
    plan.longest_split_line = longest;
    Ok(plan)
}

/// The lines of `text` without their terminators: `\n`, `\r\n` and a
/// lone `\r` end a line, and a terminator at the very end starts no new
/// line (as the text store counts them).
pub(crate) fn line_ranges(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let b = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        while i < b.len() {
            let c = b[i];
            if c == b'\n' || c == b'\r' {
                let range = start..i;
                i += if c == b'\r' && b.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
                return Some(range);
            }
            i += 1;
        }
        done = true;
        (start < b.len() || b.is_empty()).then_some(start..b.len())
    })
}

/// What `layout` reports: a row starts, or a piece joins the row.
pub(crate) enum Event {
    Row { depth: usize },
    Piece(Piece),
}

/// Splits one line of valid data into rows, starting at `depth`.
fn layout(text: &str, range: Range<usize>, depth: usize, mut emit: impl FnMut(Event)) {
    let mut depth = depth;
    let start_depth = depth;
    let mut previous: Option<Tok> = None;
    let mut toks = tokens(text, range).peekable();
    while let Some((range, tok)) = toks.next() {
        let new_row = match previous {
            None | Some(Tok::Comma) => true,
            Some(Tok::Open) => tok != Tok::Close,
            Some(_) => tok == Tok::Close,
        };
        if tok == Tok::Close {
            depth = depth.saturating_sub(1);
        }
        if new_row {
            emit(Event::Row { depth });
        }
        let class = match tok {
            Tok::Str if toks.peek().is_some_and(|(_, next)| *next == Tok::Colon) => Class::Key,
            Tok::Str => Class::String,
            Tok::Number => Class::Number,
            Tok::Constant => Class::Constant,
            Tok::Open | Tok::Close | Tok::Comma | Tok::Colon => Class::Punctuation,
            Tok::Other => Class::Plain,
        };
        emit(Event::Piece(Piece {
            range,
            class,
            space_before: previous == Some(Tok::Colon),
        }));
        if tok == Tok::Open {
            depth += 1;
        }
        previous = Some(tok);
    }
    if previous.is_none() {
        emit(Event::Row { depth: start_depth });
    }
}

impl Plan {
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// How a line is shown: formatted from `Some(depth)`, or as it is
    /// (`None`) when it is a JSON Lines line that is not one value.
    fn start_depth(&self, text: &str, line: usize, range: &Range<usize>) -> Option<usize> {
        match self.kind {
            Kind::Json => Some(
                self.depths
                    .get(line.wrapping_sub(1))
                    .map_or(0, |d| *d as usize),
            ),
            // Not asked: `rows` and `row_count` scan XML themselves.
            Kind::Xml => Some(0),
            Kind::JsonLines => {
                let slice = text.get(range.clone())?;
                let blank = slice.bytes().all(is_white_space);
                (blank || validate(slice, range.start == 0, None).is_ok()).then_some(0)
            }
        }
    }

    /// The rows of source line `line` (from 1), whose text without its
    /// terminator is `text[range]`. A line gives at least one row, and
    /// a row never spans two lines.
    pub fn rows(&self, text: &str, line: usize, range: Range<usize>) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let mut push = |event| match event {
            Event::Row { depth } => rows.push(Row {
                depth,
                pieces: Vec::new(),
                broken: false,
            }),
            Event::Piece(piece) => {
                if let Some(row) = rows.last_mut() {
                    row.pieces.push(piece);
                }
            }
        };
        if self.kind == Kind::Xml {
            self.scan_xml(text, line, range, &mut push);
            return rows;
        }
        let Some(depth) = self.start_depth(text, line, &range) else {
            return vec![Row {
                depth: 0,
                pieces: vec![Piece {
                    range,
                    class: Class::Plain,
                    space_before: false,
                }],
                broken: true,
            }];
        };
        layout(text, range, depth, push);
        rows
    }

    /// How many rows `rows` would give, without building them.
    pub fn row_count(&self, text: &str, line: usize, range: Range<usize>) -> usize {
        let mut count = 0;
        let mut counting = |event| {
            if matches!(event, Event::Row { .. }) {
                count += 1;
            }
        };
        if self.kind == Kind::Xml {
            self.scan_xml(text, line, range, &mut counting);
            return count;
        }
        let Some(depth) = self.start_depth(text, line, &range) else {
            return 1;
        };
        layout(text, range, depth, counting);
        count
    }

    /// Reports the rows of XML line `line` from the state it starts in.
    fn scan_xml(&self, text: &str, line: usize, range: Range<usize>, emit: &mut impl FnMut(Event)) {
        let mut state = self
            .starts
            .get(line.wrapping_sub(1))
            .copied()
            .unwrap_or_default();
        xml::scan(text, &self.kept, range, &mut state, emit);
    }

    /// The bytes of the longest line that splits into 2+ rows; 0 when
    /// none does.
    pub fn longest_split_line(&self) -> usize {
        self.longest_split_line
    }
}
