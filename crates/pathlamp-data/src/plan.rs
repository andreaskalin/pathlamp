use std::ops::Range;

use crate::Kind;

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
#[derive(Debug, Clone)]
pub struct Plan {
    kind: Kind,
}

/// One pass over the whole text: is it valid, and at what depth does
/// each line start.
pub fn plan(text: &str, kind: Kind) -> Result<Plan, Stopped> {
    let _ = (text, kind);
    todo!()
}

impl Plan {
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The rows of source line `line` (from 1), whose text without its
    /// terminator is `text[range]`.
    pub fn rows(&self, text: &str, line: usize, range: Range<usize>) -> Vec<Row> {
        let _ = (text, line, range);
        todo!()
    }

    /// How many rows `rows` would give, without building them.
    pub fn row_count(&self, text: &str, line: usize, range: Range<usize>) -> usize {
        let _ = (text, line, range);
        todo!()
    }

    /// The bytes of the longest line that splits into 2+ rows; 0 when
    /// none does.
    pub fn longest_split_line(&self) -> usize {
        todo!()
    }
}
