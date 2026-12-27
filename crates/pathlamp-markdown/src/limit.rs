//! What comrak is not given as markup, because a small text of it takes very
//! much memory or time: the marks of a line past [`MARKS`] of them, and tables
//! whose rows miss more than [`MISSING_CELLS`] cells.
//!
//! comrak looks at all the `>` ahead again at each `>` of a line, and every
//! later line walks through all the blocks that are open. It fills every row
//! of a table up to the columns of the header, at about 170 bytes a cell; its
//! own limit on that never counts in 0.55.
//!
//! [`find`] looks at the text once, before comrak does, and gives the places
//! at which one byte has to be something else for this. That byte gets a
//! stand-in ([`StandIns`]), a byte that means nothing in markdown and that the
//! text does not have, so all lengths and places stay as they are, and what
//! comrak makes of it is turned back in the spans. Code and HTML are read from
//! the source by their places, and nothing is changed there.

use crate::prefix::Walk;
use pathlamp_model::{Block, BlockKind, Document, Span};
use std::borrow::Cow;

/// The marks of a line (`>`, `-`, `1.`, `[^a]:`) that open or go on with a
/// block; two columns of indent count as one. The first mark past them is
/// text, and all that follows on the line. Layout draws two cells for each
/// block around a line, so this bounds what a line takes there too.
const MARKS: usize = 16;

/// The most cells that the tables of a document may miss, all of them
/// together: how many more there would be if every row had as many as its
/// header. Only cells that are not written count, so a complete table never
/// comes near this, however large it is. It is the limit comrak has in later
/// versions, about 85 MB of its tree. A table that would go past it is text.
const MISSING_CELLS: usize = 500_000;

/// What is found in a text.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// The places of the bytes that need a stand-in.
    pub(crate) places: Vec<usize>,
    /// Those of them that are in the row under the header of a table which
    /// is text for it, unless the lines are code or HTML.
    tables: Vec<usize>,
}

/// Lines without an empty one between them. All rows of a table are in one
/// such run. Where in it a table ends is not looked for: every line after a
/// delimiter row counts as a row, of the widest table so far.
#[derive(Debug, Default)]
struct Run {
    columns: usize,
    missing: usize,
    /// The first byte of each line that can be the delimiter row of a table
    /// with more than one column.
    delimiters: Vec<usize>,
    /// The first of them that is under a line of as many cells.
    table: Option<usize>,
    /// The cells of the line before.
    above: usize,
}

impl Run {
    /// Adds `row`, a line without its marks, which starts at `start`.
    fn push(&mut self, row: &str, start: usize) {
        let cells = cells(row);
        if cells > 1
            && let Some(first) = delimiter(row)
        {
            let place = start + first;
            self.delimiters.push(place);
            if self.above == cells {
                self.table.get_or_insert(place);
            }
            self.columns = self.columns.max(cells);
        }
        let missing = self.columns.saturating_sub(cells);
        self.missing = self.missing.saturating_add(missing);
        self.above = cells;
    }
}

impl Found {
    /// Ends `run` in a document that misses `missing` cells before it, and
    /// gives how many it misses with it.
    fn end(&mut self, run: Run, missing: usize) -> usize {
        let with = missing.saturating_add(run.missing);
        if with <= MISSING_CELLS {
            return with;
        }
        self.places.extend(run.delimiters);
        self.tables.extend(run.table);
        missing
    }
}

/// Whether a table of `doc`, a markdown document, is shown as text because
/// too many of its cells are missing.
pub fn has_table_as_text(doc: &Document) -> bool {
    let read = readable(doc.text.text());
    let from = doc.front_matter.map_or(0, |matter| matter.end.offset);
    let tables = find(&read, from).tables;
    !tables.is_empty() && has_paragraph_at(&doc.blocks, &tables)
}

/// Whether one of `places`, in their order, is in a paragraph in `blocks`.
fn has_paragraph_at(blocks: &[Block], places: &[usize]) -> bool {
    blocks.iter().any(|block| {
        let next = places.partition_point(|&at| at < block.source.start.offset);
        let is_in = |&at: &usize| at < block.source.end.offset;
        block.kind == BlockKind::Paragraph && places.get(next).is_some_and(is_in)
            || has_paragraph_at(&block.children, places)
    })
}

/// `text` without NUL, which comrak would make longer: a space is in its
/// place.
pub(crate) fn readable(text: &str) -> Cow<'_, str> {
    if text.contains('\0') {
        text.replace('\0', " ").into()
    } else {
        text.into()
    }
}

/// What has to be hidden from comrak in `text`, from the byte `from` on, the
/// end of the front matter.
pub(crate) fn find(text: &str, from: usize) -> Found {
    let mut found = Found::default();
    let (mut run, mut missing) = (Run::default(), 0);
    let mut start = from;
    while start < text.len() {
        let rest = &text[start..];
        let line = &rest[..rest.find(['\n', '\r']).unwrap_or(rest.len())];
        let (end, is_past) = marks_end(line, start == 0);
        if is_past {
            found.places.push(start + end);
        }
        // Only blanks behind the marks: this ends a table.
        if end == line.len() {
            missing = found.end(std::mem::take(&mut run), missing);
        } else {
            run.push(&line[end..], start + end);
        }
        let ending = &rest[line.len()..];
        start += line.len() + if ending.starts_with("\r\n") { 2 } else { 1 };
    }
    found.end(run, missing);
    found
}

/// How many cells `row` has if it is a row of a table. Where a backslash is
/// before a pipe it can be one more.
fn cells(row: &str) -> usize {
    let row = row.trim_end_matches(TABLE_BLANKS);
    let row = row.strip_prefix('|').unwrap_or(row);
    let bytes = row.as_bytes();
    let between = |&(at, &byte): &(usize, &u8)| {
        byte == b'|' && at + 1 < bytes.len() && (at == 0 || bytes[at - 1] != b'\\')
    };
    1 + bytes.iter().enumerate().filter(between).count()
}

/// The first byte of `row` that is no blank, if it is made of the characters
/// of the row under a table's header.
fn delimiter(row: &str) -> Option<usize> {
    let marks = ['|', '-', ':'];
    let is_one = row.contains('-')
        && row
            .chars()
            .all(|c| marks.contains(&c) || TABLE_BLANKS.contains(&c));
    row.find(marks).filter(|_| is_one)
}

/// What comrak takes for blanks in a row of a table.
const TABLE_BLANKS: [char; 4] = [' ', '\t', '\x0b', '\x0c'];

/// Where the marks at the start of `line` end, behind the blanks after them,
/// and whether that is at the first mark past the limit.
fn marks_end(line: &str, is_first: bool) -> (usize, bool) {
    let mut walk = Walk::new(line, if is_first { 1 } else { 2 });
    let mut count = 0;
    // No thematic break starts before this byte.
    let mut no_break = 0;
    loop {
        let indent = walk.indent();
        walk.advance(indent);
        let rest = walk.rest();
        if walk.at >= no_break {
            let (len, is_break) = thematic_break(rest);
            if is_break {
                return (walk.at, false);
            }
            no_break = walk.at + len;
        }
        let Some(mark) = mark(rest) else {
            return (walk.at, false);
        };
        count += 1 + indent / 2;
        if count > MARKS {
            return (walk.at, true);
        }
        // The mark, and the blanks after it that are its own.
        match mark {
            Mark::Quote => {
                walk.advance(1);
                if walk.blanks() > 0 {
                    walk.advance(1);
                }
            }
            Mark::Item(len) => {
                walk.advance(len);
                let space = walk.indent();
                let is_blank = walk.blanks() == walk.rest().len();
                walk.advance(if is_blank || space > 4 { 1 } else { space });
            }
            Mark::Footnote(len) => {
                walk.advance(len);
                walk.advance(walk.indent());
            }
        }
    }
}

/// A mark that opens a block, with its length in bytes.
enum Mark {
    Quote,
    Item(usize),
    Footnote(usize),
}

/// The mark `rest`, a part of a line up to its end, starts with.
fn mark(rest: &[u8]) -> Option<Mark> {
    let is_blank = |at: usize| matches!(rest.get(at), None | Some(b' ' | b'\t'));
    match rest.first()? {
        b'>' => Some(Mark::Quote),
        b'-' | b'+' | b'*' => is_blank(1).then_some(Mark::Item(1)),
        b'0'..=b'9' => {
            let digits = rest.iter().take(10).take_while(|b| b.is_ascii_digit());
            let digits = digits.count();
            let is_mark = digits < 10
                && matches!(rest.get(digits), Some(b'.' | b')'))
                && is_blank(digits + 1);
            is_mark.then_some(Mark::Item(digits + 1))
        }
        b'[' => {
            let label = rest.strip_prefix(b"[^")?;
            let end = label
                .iter()
                .position(|b| matches!(b, b']' | b' ' | b'\t'))?;
            (end > 0 && label[end..].starts_with(b"]:")).then_some(Mark::Footnote(end + 4))
        }
        _ => None,
    }
}

/// How many bytes at the start of `rest`, a part of a line up to its end,
/// could be of one thematic break, and whether they are one. If not, none
/// starts in them.
fn thematic_break(rest: &[u8]) -> (usize, bool) {
    let Some(&first @ (b'-' | b'*' | b'_')) = rest.first() else {
        return (0, false);
    };
    let other = |&b: &u8| b != first && !matches!(b, b' ' | b'\t');
    let len = rest.iter().position(other).unwrap_or(rest.len());
    let count = rest[..len].iter().filter(|&&b| b == first).count();
    (len, len == rest.len() && count >= 3)
}

/// The bytes that can be a stand-in: punctuation without a meaning in
/// markdown, as the bytes they stand for are punctuation, then the control
/// characters that are not white space.
fn candidates() -> impl Iterator<Item = u8> {
    let controls = (0x01..=0x08).chain(0x0e..=0x1f).chain([0x7f]);
    PUNCTUATION.iter().copied().chain(controls)
}

const PUNCTUATION: &[u8] = b"{}^$%;,?";

/// The bytes that stand for others in what comrak reads.
#[derive(Debug)]
pub(crate) struct StandIns {
    /// Each stand-in, with what it stands for.
    pairs: Vec<(char, char)>,
}

impl StandIns {
    /// Stand-ins for the bytes of `text` at `places`, one for each different
    /// byte. `None` if the text has too many of the candidates itself.
    pub(crate) fn new(text: &str, places: &[usize]) -> Option<Self> {
        let used = bytes_shown(text);
        let mut free = candidates().filter(|&b| !used[usize::from(b)]);
        let mut pairs: Vec<(char, char)> = Vec::new();
        for &at in places {
            let own = char::from(text.as_bytes()[at]);
            if pairs.iter().all(|pair| pair.1 != own) {
                pairs.push((char::from(free.next()?), own));
            }
        }
        Some(StandIns { pairs })
    }

    /// `text` with the stand-ins at `places`, where it has the bytes they
    /// were made for, or a blank.
    pub(crate) fn put_in(&self, text: &str, places: &[usize]) -> String {
        let mut bytes = text.as_bytes().to_vec();
        for &at in places {
            let own = char::from(bytes[at]);
            if let Some(pair) = self.pairs.iter().find(|pair| pair.1 == own) {
                bytes[at] = pair.0 as u8;
            }
        }
        String::from_utf8(bytes).expect("an ASCII byte is put in the place of another")
    }

    /// Puts back in `spans` what the stand-ins stand for.
    pub(crate) fn put_back(&self, spans: &mut [Span]) {
        for span in spans {
            self.put_back_in(&mut span.text);
            if let Some(link) = &mut span.link {
                self.put_back_in(&mut link.target);
                link.title.iter_mut().for_each(|t| self.put_back_in(t));
            }
            self.put_back(&mut span.children);
        }
    }

    fn put_back_in(&self, text: &mut String) {
        let own = |c: char| {
            self.pairs
                .iter()
                .find(|pair| pair.0 == c)
                .map(|pair| pair.1)
        };
        if text.contains(|c| own(c).is_some()) {
            *text = text.chars().map(|c| own(c).unwrap_or(c)).collect();
        }
    }
}

/// Which ASCII characters a document of `text` can show: those in the text and
/// those that a character reference (`&#1;`) in it stands for. With a named
/// one (`&comma;`) that can be any punctuation.
fn bytes_shown(text: &str) -> [bool; 256] {
    let mut shown = [false; 256];
    for byte in text.bytes() {
        shown[usize::from(byte)] = true;
    }
    for (at, _) in text.match_indices('&') {
        let rest = &text[at + 1..];
        let (digits, radix) = match rest.as_bytes() {
            [b'#', b'x' | b'X', ..] => (&rest[2..], 16),
            [b'#', ..] => (&rest[1..], 10),
            [b'a'..=b'z' | b'A'..=b'Z', ..] => {
                for &byte in PUNCTUATION {
                    shown[usize::from(byte)] = true;
                }
                continue;
            }
            _ => continue,
        };
        // comrak takes no reference with more digits.
        let digits = digits.chars().take(8).map_while(|c| c.to_digit(radix));
        let code = digits.fold(0, |code, digit| code * radix + digit);
        if let Some(shown) = shown.get_mut(code as usize) {
            *shown = true;
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use pathlamp_text::TextStore;

    fn parsed(md: &str) -> Document {
        parse("t.md", TextStore::from_bytes(md.as_bytes()))
    }

    fn text(spans: &[Span]) -> String {
        let own = |span: &Span| format!("{}{}", span.text, text(&span.children));
        spans.iter().map(own).collect()
    }

    /// The innermost of the first blocks.
    fn innermost(doc: &Document) -> &Block {
        let mut block = &doc.blocks[0];
        while let Some(first) = block.children.first() {
            block = first;
        }
        block
    }

    /// `rest` is the text of the paragraph behind as many `>` as there can be,
    /// and `md` is behind it.
    #[track_caller]
    fn assert_text(rest: &str, shown: &str, md: &str) {
        let doc = parsed(&format!("{}{rest}{md}", ">".repeat(MARKS)));
        assert_eq!(text(&innermost(&doc).spans), shown, "{rest:?} {md:?}");
    }

    #[test]
    fn a_stand_in_is_not_what_a_character_reference_shows() {
        // The first of the candidates is `{`.
        for reference in ["&#123;", "&#x7b;", "&#x07B;", "&lcub;", "&#0000123;"] {
            assert_text(&format!("> {reference}"), "> {", "\n");
        }
        // With no punctuation left, it is a control character.
        assert_text("> {}^$%;,?&#1;&#x2;", "> {}^$%;,?\u{1}\u{2}", "\n");
    }

    #[test]
    fn different_marks_have_different_stand_ins() {
        let deep = ">".repeat(MARKS);
        let marks = ["> a", "- a", "+ a", "* a", "1. a", "7) a", "[^b]: a"];
        let md: String = marks.iter().map(|m| format!("{deep}{m}\n")).collect();
        let doc = parsed(&md);
        assert_eq!(text(&innermost(&doc).spans), marks.join("\n"));
    }

    #[test]
    fn what_is_hidden_is_put_back_in_an_address_and_a_title() {
        let deep = ">".repeat(MARKS);
        let doc = parsed(&format!("{deep}[a](\n{deep}>u \"t\n{deep}>v\")\n"));
        let link = innermost(&doc).spans[0].link.as_ref().expect("a link");
        assert_eq!(link.target, ">u");
        assert_eq!(link.title.as_deref(), Some("t\n>v"));
    }

    #[test]
    fn emphasis_is_as_behind_the_mark_itself() {
        let doc = parsed(&format!("{}>_a_\n", ">".repeat(MARKS)));
        let spans = &innermost(&doc).spans;
        assert_eq!((spans.len(), text(spans)), (2, ">a".to_string()));
    }

    #[test]
    fn a_byte_order_mark_and_front_matter_are_passed_over() {
        let marks = ">".repeat(MARKS + 2);
        for start in ["\u{feff}", "---\n>>>>>>>>>>>>>>>>>>>>>\n---\n", ""] {
            for end in ["\n", "\r", "\r\n"] {
                let doc = parsed(&format!("{start}{marks}a{end}{marks}b{end}"));
                assert_eq!(text(&innermost(&doc).spans), ">>a\n>>b");
            }
        }
    }

    /// Nothing is left to stand for a mark, so the text is shown as code.
    #[test]
    fn a_text_with_every_candidate_loses_nothing() {
        let all: String = candidates().map(char::from).collect();
        for start in ["", "\u{feff}", "---\na: b\n---\n"] {
            let body = format!("{}a{all}b\n# c", ">".repeat(MARKS + 1));
            let doc = parsed(&format!("{start}{body}\n"));
            assert_eq!(doc.blocks.len(), 1);
            let block = &doc.blocks[0];
            assert!(matches!(block.kind, BlockKind::Code { .. }));
            let source = block.source.start.offset..block.source.end.offset;
            assert_eq!(&doc.text.text()[source], body);
            assert_eq!(doc.front_matter.is_some(), start.starts_with('-'));
        }
    }
}
