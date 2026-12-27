//! A quoted field of a delimited file made of pieces whose places are
//! known, and what the table laid out from it says about them.
//!
//! A character drawn is from where it is written in the file. A doubled
//! quote is drawn as one quote, from the first of the two; a line break,
//! drawn as a space, is from where the break starts.
#![allow(dead_code)]

use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, layout};
use pathlamp_text::{TextStore, graphemes};

/// What is written in a field, and what is drawn for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub written: &'static str,
    pub shown: &'static str,
}

const fn piece(written: &'static str, shown: &'static str) -> Piece {
    Piece { written, shown }
}

/// Characters that are written as they are drawn.
pub const PLAIN: [Piece; 7] = [
    piece("a", "a"),
    piece("b", "b"),
    piece(".", "."),
    piece("中", "中"),
    piece("😀", "😀"),
    piece("e\u{301}", "e\u{301}"),
    piece(" ", " "),
];
pub const TAB: Piece = piece("\t", "\t");
pub const LF: Piece = piece("\n", " ");
pub const CRLF: Piece = piece("\r\n", " ");
pub const QUOTE: Piece = piece("\"\"", "\"");

/// A table of `path` whose second record has `field`, quoted, as its
/// second field.
pub struct Table {
    pub text: String,
    /// Where each character of the field is written, in order.
    pub places: Vec<usize>,
    pub layout: Layout,
}

/// The line of the second record: the header and the divider are before.
const LINE: usize = 2;

pub fn table(path: &str, field: &[Piece]) -> Table {
    let delimiter = if path.ends_with(".tsv") { '\t' } else { ',' };
    let mut text = format!("h{delimiter}i\np{delimiter}\"");
    let mut shown = String::new();
    // Where each byte that is drawn is written.
    let mut from = Vec::new();
    for piece in field {
        for i in 0..piece.shown.len() {
            // A break and a doubled quote are one byte drawn, from their start.
            from.push(text.len() + i);
        }
        shown.push_str(piece.shown);
        text.push_str(piece.written);
    }
    text.push_str("\"\n");
    let mut at = 0;
    let places = graphemes(&shown)
        .map(|g| {
            at += g.len();
            from[at - g.len()]
        })
        .collect();
    let layout = laid_out(path, &text, 1_000_000);
    Table {
        text,
        places,
        layout,
    }
}

pub fn laid_out(path: &str, text: &str, width: usize) -> Layout {
    let doc = pathlamp_source::parse_table(path, TextStore::from_bytes(text.as_bytes()));
    layout(&doc, width, &LayoutOptions::default(), Glyphs::Unicode)
}

impl Table {
    /// The units of the second record's line that are from the field: the
    /// column, the width and the offset of each.
    pub fn drawn(&self) -> Vec<(usize, usize, usize)> {
        // Past `h,i`, its line end, `p`, the delimiter and the quote.
        let field = 7;
        self.layout
            .map
            .units(LINE)
            .filter(|unit| unit.offset >= field - 1)
            .map(|unit| (unit.col, unit.width, unit.offset))
            .collect()
    }

    /// Why a character of the field is not mapped from and to where it is
    /// written, if one is not.
    pub fn wrong(&self) -> Option<String> {
        let drawn = self.drawn();
        let offsets: Vec<usize> = drawn.iter().map(|&(_, _, offset)| offset).collect();
        if offsets != self.places {
            return Some(format!(
                "{:?}: the characters are drawn from {offsets:?}, written at {:?}",
                self.text, self.places
            ));
        }
        for (col, width, offset) in drawn {
            let first = Cell { line: LINE, col };
            let back = self.layout.map.to_cell(offset);
            if back != Some(first) {
                return Some(format!(
                    "{:?}: {offset} is shown at {back:?}, not {first:?}",
                    self.text
                ));
            }
            for col in col..col + width {
                let source = self.layout.map.to_source(Cell { line: LINE, col });
                if source != Some(offset) {
                    return Some(format!(
                        "{:?}: column {col} is from {source:?}, not {offset}",
                        self.text
                    ));
                }
            }
        }
        None
    }
}

/// Every character of `field` is mapped to where it is written and back,
/// in a `.csv` and in a `.tsv` file.
#[track_caller]
pub fn assert_places(field: &[Piece]) {
    for path in ["t.csv", "t.tsv"] {
        if let Some(wrong) = table(path, field).wrong() {
            panic!("{path}: {wrong}");
        }
    }
}

/// The pieces of `value`, in which `\n` and `\r\n` are line breaks, `"`
/// is a quote and the rest is written as it is drawn.
pub fn pieces(value: &str) -> Vec<Piece> {
    let known = [CRLF, LF, TAB, QUOTE]
        .into_iter()
        .chain(PLAIN)
        .collect::<Vec<_>>();
    let mut rest = value;
    let mut out = Vec::new();
    while !rest.is_empty() {
        // Any other letter is written as it is drawn too.
        const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
        if let Some(at) = rest.chars().next().and_then(|c| LETTERS.find(c))
            && !rest.starts_with("e\u{301}")
        {
            out.push(piece(&LETTERS[at..=at], &LETTERS[at..=at]));
            rest = &rest[1..];
            continue;
        }
        let found = known
            .iter()
            .map(|&p| (if p == QUOTE { "\"" } else { p.written }, p))
            .find(|(written, _)| rest.starts_with(written));
        let (written, piece) = found.unwrap_or_else(|| panic!("no piece for {rest:?}"));
        out.push(piece);
        rest = &rest[written.len()..];
    }
    out
}
