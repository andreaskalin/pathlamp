//! What comrak is not given as markup, because a small text of it takes very
//! much memory or time: the marks of a line past [`MARKS`] of them, and tables
//! whose rows miss more than [`MISSING_CELLS`] cells.
//!
//! comrak looks at all the `>` ahead again at each `>` of a line, and every
//! later line walks through all the blocks that are open. It fills every row
//! of a table up to the columns of the header, at about 170 bytes a cell; its
//! own limit on that never counts in 0.55.
//!
//! [`find`] looks at the text once, before comrak does. For a mark past the
//! limit it gives the place of one byte that has to be something else. That
//! byte gets a stand-in ([`StandIns`]), a byte that means nothing in markdown
//! and that the text does not have, so all lengths and places stay as they
//! are, and what comrak makes of it is turned back in the spans. Code and HTML
//! are read from the source by their places, and nothing is changed there.
//!
//! A table past the limit is given to comrak with one column, which misses no
//! cell: its header without pipes, and `---|` under it. So it ends where it
//! would, and its lines are shown from the source, as they are written. Not
//! everything that looks like a table is one, so comrak reads the text twice:
//! first a [`draft`], of which only the lines of its tables are asked.

use crate::prefix::Walk;
use pathlamp_model::{Block, BlockKind, Document, Span};
use std::borrow::Cow;
use std::ops::Range;

/// The marks of a line (`>`, `-`, `1.`, `[^a]:`) that open or go on with a
/// block; two columns of indent count as one, so a list indented by four
/// columns has eight levels. The first mark past them is text, and all that
/// follows on the line. Layout draws two cells for each
/// block around a line, so this bounds what a line takes there too.
const MARKS: usize = 16;

/// The most cells that the tables of a document may miss, all of them
/// together: how many more there would be if every row had as many as its
/// header. Only cells that are not written count, so a complete table never
/// comes near this, however large it is. It is the limit comrak has in later
/// versions, about 85 MB of its tree. A table that would go past it is text.
pub(crate) const MISSING_CELLS: usize = 500_000;

/// What is found in a text.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// The first byte of each mark that is text.
    pub(crate) marks: Vec<usize>,
    /// The delimiter rows of the tables past the limit, and all others among
    /// the same lines, in their order.
    pub(crate) delimiters: Vec<Delimiter>,
}

/// A line that looks like the one under the header of a table.
#[derive(Debug)]
pub(crate) struct Delimiter {
    /// The row, without marks and blanks around it.
    pub(crate) own: Range<usize>,
    pub(crate) cells: usize,
    /// The line above, `None` if it is empty.
    above: Option<Above>,
    fit: Fit,
}

impl Delimiter {
    /// Whether the line above has as many cells for certain.
    fn has_same_cells(&self) -> bool {
        self.above
            .as_ref()
            .is_some_and(|line| line.cells == self.cells && !line.has_label)
    }
}

/// Whether the line above a delimiter row has as many cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Yes,
    /// Only if comrak reads what is before its first pipe as a cell.
    WithOneMore,
    No,
}

/// A line that is not empty, for the one under it.
#[derive(Debug, Clone)]
struct Above {
    line: Range<usize>,
    /// Where its marks end.
    row: usize,
    cells: usize,
    is_delimiter: bool,
    /// Whether it starts with a pipe, but for what can be the start of its
    /// text: a lazy line has its indent as a cell, and marks can be text.
    is_indented: bool,
    /// Whether a pipe is in the label of a footnote at its start, which can
    /// be text and then has cells too.
    has_label: bool,
}

impl Above {
    /// Whether it has `cells` cells.
    fn fit(&self, cells: usize) -> Fit {
        // For one with a label it is looked at again, when it is known what
        // is text (see `Ctx::find_written` in `crate::blocks`).
        if self.cells == cells || self.has_label {
            Fit::Yes
        } else if self.is_indented && self.cells + 1 == cells {
            Fit::WithOneMore
        } else {
            Fit::No
        }
    }
}

/// A table that is shown as it is written.
#[derive(Debug)]
pub(crate) struct Written {
    /// The text of its header line, behind what blocks around it take off.
    pub(crate) header: Range<usize>,
    /// The row under it, as in [`Delimiter`].
    pub(crate) delimiter: Range<usize>,
}

/// Lines that can be rows of one table: none of them but the first ends a
/// table before it. Every line after a delimiter row counts as a row of the
/// widest table so far.
#[derive(Debug, Default)]
struct Run {
    /// How many `>` each line starts with, as the rows of a table all have
    /// the same.
    quotes: usize,
    columns: usize,
    missing: usize,
    delimiters: Vec<Delimiter>,
}

impl Run {
    /// Adds `line`, which is at `start`, has `head` at its start and is
    /// under `above`.
    fn push(&mut self, line: &str, start: usize, head: &Head, above: Option<Above>) -> Above {
        let row = &line[head.end..];
        let at = start + head.end;
        let cells = cells(row);
        let delimiter = delimiter(row).filter(|_| !head.is_past);
        let is_delimiter = delimiter.is_some();
        if let Some(own) = delimiter {
            if cells > 1 {
                self.columns = self.columns.max(cells);
            }
            self.delimiters.push(Delimiter {
                own: at + own.start..at + own.end,
                cells,
                fit: above.as_ref().map_or(Fit::No, |above| above.fit(cells)),
                above,
            });
        }
        let missing = self.columns.saturating_sub(cells);
        self.missing = self.missing.saturating_add(missing);
        Above {
            line: start..start + line.len(),
            row: at,
            cells,
            is_delimiter,
            is_indented: head.is_indented && row.starts_with('|'),
            has_label: line[..head.end].contains('|'),
        }
    }
}

impl Found {
    /// Ends `run` in a document that misses `missing` cells before it, and
    /// gives how many it misses with it.
    fn end(&mut self, run: Run, missing: usize, most_missing: usize) -> usize {
        let with = missing.saturating_add(run.missing);
        if with <= most_missing {
            return with;
        }
        self.delimiters.extend(run.delimiters);
        missing
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.marks.is_empty() && self.delimiters.is_empty()
    }
}

/// Whether a table of `doc`, a markdown document, is shown as text because
/// too many of its cells are missing.
pub fn has_table_as_text(doc: &Document) -> bool {
    let read = readable(doc.text.text());
    let from = doc.front_matter.map_or(0, |matter| matter.end.offset);
    let mut found = find(&read, from, MISSING_CELLS).delimiters;
    found.retain(|row| row.cells > 1 && row.fit != Fit::No);
    !found.is_empty() && has_paragraph_of(&doc.blocks, &found)
}

/// Whether one of the tables of `delimiters` is a paragraph in `blocks`.
fn has_paragraph_of(blocks: &[Block], delimiters: &[Delimiter]) -> bool {
    blocks.iter().any(|block| {
        let (start, end) = (block.source.start.offset, block.source.end.offset);
        // The next one whose row is on a line after the paragraph's first.
        let next = delimiters.partition_point(|row| row.own.start <= start);
        let is_it = |row: &Delimiter| {
            let header = row.above.as_ref().map(|above| &above.line);
            header.is_some_and(|line| line.contains(&start)) && row.own.start < end
        };
        block.kind == BlockKind::Paragraph && delimiters.get(next).is_some_and(is_it)
            || has_paragraph_of(&block.children, delimiters)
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
/// end of the front matter, if its tables may miss `most_missing` cells.
pub(crate) fn find(text: &str, from: usize, most_missing: usize) -> Found {
    let mut found = Found::default();
    let (mut run, mut missing) = (Run::default(), 0);
    let mut above = None;
    let mut start = from;
    while start < text.len() {
        let rest = &text[start..];
        let line = &rest[..rest.find(['\n', '\r']).unwrap_or(rest.len())];
        let ending = &rest[line.len()..];
        let head = head(line, start == 0);
        if head.is_past {
            found.marks.push(start + head.end);
        }
        let row = &line[head.end..];
        // comrak can read the last line otherwise if it has no ending.
        let ends_table = !ending.is_empty()
            && (head.has_block || !head.is_past && starts_block(row))
            || row.is_empty() && !head.has_block;
        if ends_table || head.quotes != run.quotes {
            missing = found.end(std::mem::take(&mut run), missing, most_missing);
            run.quotes = head.quotes;
        }
        above = if ends_table && row.is_empty() {
            None
        } else {
            Some(run.push(line, start, &head, above))
        };
        start += line.len() + if ending.starts_with("\r\n") { 2 } else { 1 };
    }
    found.end(run, missing, most_missing);
    found
}

/// Whether `row`, a line without its marks, starts a block that ends any table
/// before it: a heading, a fence, or HTML of some kinds. In a table comrak
/// 0.55 looks for each of them before it looks for a row, and if the line is
/// indented by four columns or more it is code, which ends the table too. The
/// other kinds of HTML count as rows, which is the safe side.
fn starts_block(row: &str) -> bool {
    let after = |start: &str| {
        let head = row.get(..start.len())?;
        head.eq_ignore_ascii_case(start)
            .then(|| &row[start.len()..])
    };
    let is_heading = || {
        let rest = row.trim_start_matches('#');
        (1..=6).contains(&(row.len() - rest.len())) && rest.starts_with([' ', '\t'])
    };
    let is_fence = || {
        after("~~~").is_some()
            || after("```").is_some_and(|rest| !rest.trim_start_matches('`').contains('`'))
    };
    let is_html = || {
        let tags = [
            "<pre",
            "<script",
            "<style",
            "<textarea",
            "<div",
            "<details",
            "<p",
            "<table",
        ];
        after("<!--").is_some()
            || tags
                .iter()
                .any(|tag| after(tag).is_some_and(|rest| rest.starts_with([' ', '\t', '>'])))
    };
    is_heading() || is_fence() || is_html()
}

/// `text`, in which the marks have their stand-ins, as comrak is to read it:
/// with one column in the tables `written`, and a stand-in in every other of
/// `delimiters` that has as many cells as the line above. One with other cells
/// is left: comrak looks for no table in the rest of its paragraph.
pub(crate) fn narrow(
    text: &str,
    delimiters: &[Delimiter],
    written: &[Written],
    stand_ins: &StandIns,
) -> String {
    let others = delimiters
        .iter()
        .filter(|row| row.cells > 1 && row.has_same_cells())
        .map(|row| row.own.start);
    let pipes = written.iter().flat_map(|table| {
        let start = table.header.start;
        pipes(&text[table.header.clone()]).map(move |at| start + at)
    });
    let mut bytes = stand_ins.put_in(text, others.chain(pipes)).into_bytes();
    // After the headers: a line can be one and a delimiter row.
    for table in written {
        let Range { start, end } = table.delimiter;
        bytes[start..end - 1].fill(b'-');
        bytes[end - 1] = b'|';
    }
    String::from_utf8(bytes).expect("a delimiter row is ASCII")
}

/// `text` for comrak to say where the tables of `delimiters` are, without
/// the cost of them: each delimiter row has at most four cells here. It has as
/// many as the line above if it does in `text`, and not as many if not, so
/// comrak makes the same tables. Only the lines are where they are in `text`.
pub(crate) fn draft(text: &str, delimiters: &[Delimiter]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    // The cells the last delimiter row has here.
    let mut last = 1;
    for row in delimiters {
        // The cells the line above has here, if it has none more.
        let mut above = 1;
        match &row.above {
            Some(line) if line.is_delimiter => above = last,
            Some(line) => {
                // The first pipe stays if there can be a cell before it.
                let first = line.row + usize::from(line.is_indented);
                out.push_str(&text[done..first]);
                done = first;
                for at in pipes(&text[line.row..line.line.end]).map(|at| line.row + at) {
                    if at >= first {
                        out.push_str(&text[done..at]);
                        out.push('{');
                        done = at + 1;
                    }
                }
            }
            None => {}
        }
        last = match row.fit {
            Fit::Yes => above,
            Fit::WithOneMore if above < 4 => above + 1,
            _ if above > 2 => 1,
            _ => above + 2,
        };
        out.push_str(&text[done..row.own.start]);
        out.push_str(if text[row.own.clone()].starts_with('|') {
            "|"
        } else {
            ""
        });
        out.push_str(&"-|".repeat(last));
        done = row.own.end;
    }
    out.push_str(&text[done..]);
    out
}

/// How many cells `row` has if it is a row of a table, as comrak counts them:
/// a pipe with a backslash before it is always text.
pub(crate) fn cells(row: &str) -> usize {
    let row = row.trim_end_matches(TABLE_BLANKS);
    let inner = row.strip_prefix('|').unwrap_or(row);
    1 + pipes(inner).filter(|at| at + 1 < inner.len()).count()
}

/// The pipes in `row` that are between cells.
fn pipes(row: &str) -> impl Iterator<Item = usize> {
    let bytes = row.as_bytes();
    (0..bytes.len()).filter(|&at| bytes[at] == b'|' && (at == 0 || bytes[at - 1] != b'\\'))
}

/// Where in `row`, a line without its marks, a delimiter row of a table is, if
/// it is made of the characters of one. A line of dashes alone is none, as it
/// is the underline of a heading first.
fn delimiter(row: &str) -> Option<Range<usize>> {
    let marks = ['|', '-', ':'];
    let is_one = row.contains('-')
        && row.contains(|c| !matches!(c, '-' | ' ' | '\t'))
        && row
            .chars()
            .all(|c| marks.contains(&c) || TABLE_BLANKS.contains(&c));
    (is_one).then(|| row.find(marks).unwrap_or(0)..row.trim_end_matches(TABLE_BLANKS).len())
}

/// What comrak takes for blanks in a row of a table.
const TABLE_BLANKS: [char; 4] = [' ', '\t', '\x0b', '\x0c'];

/// What is at the start of a line.
struct Head {
    /// Where its marks end, behind the blanks after them, or the first mark
    /// past the limit.
    end: usize,
    /// Whether a mark past the limit is there.
    is_past: bool,
    /// How many of the marks before that are `>`.
    quotes: usize,
    /// Whether the line has a mark of another kind, or is a thematic break
    /// behind its marks: a new block, which ends any table before it.
    has_block: bool,
    /// Whether there are blanks that are no mark's own, or a mark is not
    /// `>`: part of it can be the start of a lazy line's text.
    is_indented: bool,
}

/// The marks at the start of `line`.
fn head(line: &str, is_first: bool) -> Head {
    let mut walk = Walk::new(line, if is_first { 1 } else { 2 });
    let mut head = Head {
        end: 0,
        is_past: false,
        quotes: 0,
        has_block: false,
        is_indented: false,
    };
    let mut count = 0;
    // No thematic break starts before this byte.
    let mut no_break = 0;
    loop {
        let indent = walk.indent();
        walk.advance(indent);
        head.end = walk.at;
        head.is_indented |= indent > 0 || head.has_block;
        let rest = walk.rest();
        if walk.at >= no_break {
            let (len, is_break) = thematic_break(rest);
            if is_break {
                head.has_block = true;
                return head;
            }
            no_break = walk.at + len;
        }
        let Some(mark) = mark(rest) else {
            return head;
        };
        count += 1 + indent / 2;
        if count > MARKS {
            head.is_past = true;
            return head;
        }
        // The mark, and the blanks after it that are its own.
        match mark {
            Mark::Quote => {
                head.quotes += 1;
                walk.advance(1);
                if walk.blanks() > 0 {
                    walk.advance(1);
                }
            }
            Mark::Item(len) => {
                head.has_block = true;
                walk.advance(len);
                let space = walk.indent();
                let is_blank = walk.blanks() == walk.rest().len();
                walk.advance(if is_blank || space > 4 { 1 } else { space });
            }
            Mark::Footnote(len) => {
                head.has_block = true;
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
    /// Stand-ins for the bytes of `text` that `found` needs one for, one for
    /// each different byte. `None` if the text has too many of the candidates
    /// itself.
    pub(crate) fn new(text: &str, found: &Found) -> Option<Self> {
        let used = bytes_shown(text);
        let mut free = candidates().filter(|&b| !used[usize::from(b)]);
        let rows = found.delimiters.iter().map(|row| row.own.start);
        let places = found.marks.iter().copied().chain(rows);
        let bytes = places.map(|at| char::from(text.as_bytes()[at]));
        let pipe = (!found.delimiters.is_empty()).then_some('|');
        let mut pairs: Vec<(char, char)> = Vec::new();
        for own in bytes.chain(pipe) {
            if pairs.iter().all(|pair| pair.1 != own) {
                pairs.push((char::from(free.next()?), own));
            }
        }
        Some(StandIns { pairs })
    }

    /// `text` with stand-ins for its bytes at `places`.
    pub(crate) fn put_in(&self, text: &str, places: impl IntoIterator<Item = usize>) -> String {
        let mut bytes = text.as_bytes().to_vec();
        for at in places {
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
    use comrak::nodes::NodeValue;
    use pathlamp_text::TextStore;
    use proptest::prelude::*;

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

    /// Cells of a table; `W` is a word. No word is in an address.
    const CELLS: &[&str] = &[
        "W", "W", "W", "*W*", "`W`", "[W", "W](u)", "<W", "W>", "\\| W", "[W]:", "W `", "**W",
        "~~W~~", "[^W]", "![W", "- W", "# W", "&amp; W", "\u{e9} W", "W \\",
    ];

    /// Rows of one cell that look like something else.
    const ODD_ROWS: &[&str] = &["| - |", "|-|", ":-:", "-|", "===", "--", "|:-", "=", "x"];

    /// Lines before a table. After `true` there is always an empty line, as
    /// what follows would be cut to the columns of that table.
    const BEFORE: &[(&str, bool)] = &[
        ("para", false),
        ("para | b", false),
        ("# h | b", false),
        ("---", false),
        ("===", false),
        ("- item", false),
        ("1. a | b", false),
        ("> quote", false),
        ("> [!NOTE] t", false),
        ("[a]: /u\npara", false),
        ("[^n]: note", false),
        ("```", false),
        ("~~~ a | b", false),
        ("<div>", false),
        ("<!-- c", false),
        ("    code", false),
        // Under a line of `---` without one between, comrak has the places of a
        // table wrong, large or small (`joined.rs`), and cells are lost.
        ("[a]: /u", true),
        ("x\n|-|\ny", true),
        ("|a|b|\n|-|-|\n|c|", true),
        ("a\n|-|-|", true),
    ];

    /// Lines after a table.
    const AFTER: &[&str] = &[
        "---",
        "===",
        "***",
        "- - -",
        "# h",
        "#",
        "```",
        "~~~",
        "- item",
        "-",
        "2. b",
        "> quote",
        "<div>",
        "<!-- c",
        "<b>",
        "    code",
        "[^n]: note",
        "[a]: /u\npara",
        "para",
        "| - |",
        "|-|-|",
        "|a|b|\n|-|-|\n|c|",
        "x\n|-|\ny",
    ];

    /// What the lines in a container start with: the first, and the others.
    const AROUND: &[(&str, &str)] = &[
        ("", ""),
        ("> ", "> "),
        ("> > ", "> > "),
        ("- ", "  "),
        ("1. ", "   "),
        ("> - ", ">   "),
        ("[^m]: ", "    "),
    ];

    #[derive(Debug, Clone)]
    enum Row {
        Cells(Vec<&'static str>, bool),
        Odd(&'static str),
    }

    #[derive(Debug, Clone)]
    struct Text {
        md: String,
        /// The words in the cells of the table.
        words: Vec<String>,
    }

    fn cells_of(
        columns: std::ops::RangeInclusive<usize>,
    ) -> impl Strategy<Value = Vec<&'static str>> {
        prop::collection::vec(prop::sample::select(CELLS), columns)
    }

    /// A table with what is before and after it, with an empty line between
    /// or without.
    fn a_table() -> impl Strategy<Value = Text> {
        (2usize..8).prop_flat_map(|columns| {
            let row = prop_oneof![
                4 => (cells_of(1..=columns), any::<bool>()).prop_map(|(c, end)| Row::Cells(c, end)),
                1 => prop::sample::select(ODD_ROWS).prop_map(Row::Odd),
            ];
            let blank = prop::bool::weighted(0.3);
            (
                prop::sample::select(AROUND),
                prop::collection::vec((prop::sample::select(BEFORE), blank), 0..3),
                cells_of(columns..=columns),
                prop::sample::select(&["|-", "|:-:", "| - "][..]),
                prop::collection::vec(row, 0..12),
                prop::collection::vec((prop::sample::select(AFTER), blank), 0..5),
                any::<bool>(),
            )
                .prop_map(text_of_table)
        })
    }

    type Parts = (
        (&'static str, &'static str),
        Vec<((&'static str, bool), bool)>,
        Vec<&'static str>,
        &'static str,
        Vec<Row>,
        Vec<(&'static str, bool)>,
        bool,
    );

    fn text_of_table((around, before, header, delimiter, rows, after, crlf): Parts) -> Text {
        let mut words = Vec::new();
        let mut cells = |cells: &[&str]| -> String {
            let word = |cell: &&str| {
                words.push(format!("w{}.", words.len()));
                format!("| {} ", cell.replace('W', words.last().unwrap()))
            };
            cells.iter().map(word).collect()
        };
        let mut lines = vec!["start".to_string(), String::new()];
        let blank_if = |lines: &mut Vec<String>, is_one| {
            if is_one {
                lines.push(String::new());
            }
        };
        for ((block, closed), blank) in before {
            lines.extend(block.lines().map(str::to_string));
            blank_if(&mut lines, closed || blank);
        }
        lines.push(cells(&header));
        lines.push(delimiter.repeat(header.len()));
        lines.extend(rows.iter().map(|row| match row {
            Row::Cells(row, end) => cells(row) + if *end { "|" } else { "" },
            Row::Odd(row) => row.to_string(),
        }));
        for (block, blank) in after {
            blank_if(&mut lines, blank);
            lines.extend(block.lines().map(str::to_string));
        }
        let mut md = String::new();
        for (i, line) in lines.iter().enumerate() {
            md += if i == 0 { around.0 } else { around.1 };
            md += line;
            md += if crlf { "\r\n" } else { "\n" };
        }
        Text { md, words }
    }

    /// What is shown of `blocks`: the text of spans, and code and HTML as they
    /// are in the source `md`.
    fn shown(md: &str, blocks: &[Block], out: &mut String) {
        for block in blocks {
            if matches!(block.kind, BlockKind::Code { .. } | BlockKind::Html) {
                *out += &md[block.source.start.offset..block.source.end.offset];
            }
            for spans in [&block.spans]
                .into_iter()
                .chain(block.rows.iter().flatten())
            {
                *out += &text(spans);
                out.push(' ');
            }
            shown(md, &block.children, out);
        }
    }

    /// The kind and the start of every block, a table as a paragraph.
    fn outline(blocks: &[Block], out: &mut Vec<(String, usize)>) {
        for block in blocks {
            let kind = match &block.kind {
                BlockKind::Table { .. } => &BlockKind::Paragraph,
                kind => kind,
            };
            out.push((format!("{kind:?}"), block.source.start.offset));
            outline(&block.children, out);
        }
    }

    fn within(md: &str, most_missing: usize) -> Vec<Block> {
        crate::blocks::blocks_within(&TextStore::from_bytes(md.as_bytes()), most_missing).blocks
    }

    /// Pieces of lines of tables, of other blocks, and of what is nearly one;
    /// `W` is a word. No cell in them is empty.
    const PIECES: &[&str] = &[
        "> ",
        ">",
        "- ",
        "  ",
        "    ",
        "1. ",
        "\t",
        "[^a|b]: ",
        "[^c]: ",
        ">>>>>>>>>>>>>>>>",
        "|W|W|W|W|W|W|W|W\n",
        "|-|-|-|-|-|-|-|-\n",
        "|W|W|W\n",
        "|-|-|-\n",
        "W|W\n",
        "-|-\n",
        ":-|-:\n",
        "|-\n",
        "| - |\n",
        "|W\n",
        "|W\n|W\n",
        "W\n",
        "\\|W|W\n",
        "W\\\\|W\n",
        "W\\|\n",
        "\u{b}\n",
        "|W|\u{c}\n",
        "|-|-|\u{c}\n",
        "\n",
        "\n\n",
        "\r\n",
        "\r",
        "> \n",
        "***\n",
        "- - -\n",
        "---\n",
        "===\n",
        "-\n",
        "1.",
        "# W|W\n",
        "#",
        "```\n",
        "```W|W\n",
        "```W`\n",
        "~~~\n",
        "<pre>\n",
        "<div>W\n",
        "<b>\n",
        "<!--\n",
        "-->\n",
        "`",
        "\0",
    ];

    /// Texts of a few pieces over and over, among others.
    fn soup() -> impl Strategy<Value = String> {
        let piece = || prop::sample::select(PIECES);
        prop::collection::vec(piece(), 2..8).prop_flat_map(move |few| {
            let next = prop_oneof![2 => prop::sample::select(few), 1 => piece()];
            prop::collection::vec(next, 1..40).prop_map(|pieces| {
                let mut words = 0;
                let mut md = "start\n\n".to_string();
                for part in pieces.concat().split_inclusive('W') {
                    words += 1;
                    md += &part.replace('W', &format!("w{words}."));
                }
                md
            })
        })
    }

    /// How many cells comrak fills the rows of `md` up with.
    fn filled(md: &str, most_missing: usize) -> usize {
        let store = TextStore::from_bytes(md.as_bytes());
        let mut ctx = crate::blocks::Ctx::new(&store);
        let mut read = ctx.read.to_string();
        let found = find(&read, 0, most_missing);
        if !found.is_empty() {
            let stand_ins = StandIns::new(&read, &found).expect("a free character");
            read = ctx.hide(&read, found, stand_ins);
        }
        let arena = comrak::Arena::new();
        let root = comrak::parse_document(&arena, &read, &crate::options());
        root.descendants()
            .filter(|node| matches!(node.data().value, NodeValue::TableRow(false)))
            .map(|row| {
                let cells = row.reverse_children();
                cells
                    .take_while(|cell| cell.first_child().is_none())
                    .count()
            })
            .sum()
    }

    proptest! {
        /// However few cells may be missing, every word in a cell of a table
        /// is shown, whatever lines are before and after it.
        #[test]
        fn every_word_of_a_table_past_the_limit_is_shown(
            table in a_table(),
            most_missing in 0usize..30,
        ) {
            let Text { md, words } = &table;
            let mut all = String::new();
            shown(md, &within(md, most_missing), &mut all);
            for word in words {
                prop_assert!(all.contains(word.as_str()), "no {word} in {all:?} of\n{md}");
            }
        }

        /// A table past the limit is one paragraph where the table was, and
        /// every other block is what it was.
        #[test]
        fn a_table_past_the_limit_changes_no_other_block(
            table in a_table(),
            most_missing in 0usize..30,
        ) {
            let (mut limited, mut whole) = (Vec::new(), Vec::new());
            outline(&within(&table.md, most_missing), &mut limited);
            outline(&within(&table.md, usize::MAX), &mut whole);
            prop_assert_eq!(limited, whole, "{}", table.md);
        }

        /// Every line that comrak takes for a row counts.
        #[test]
        fn comrak_fills_in_no_more_cells_than_may_be_missing(
            md in soup(),
            most_missing in 0usize..30,
        ) {
            let filled = filled(&md, most_missing);
            prop_assert!(filled <= most_missing, "{filled} in {md:?}");
        }

        /// What a limit changes is not what is shown.
        #[test]
        fn every_word_shown_without_a_limit_is_shown_with_one(
            md in soup(),
            most_missing in 0usize..30,
        ) {
            let (mut limited, mut whole) = (String::new(), String::new());
            shown(&md, &within(&md, most_missing), &mut limited);
            shown(&md, &within(&md, usize::MAX), &mut whole);
            let words = whole.split(|c: char| !c.is_ascii_alphanumeric());
            for word in words.filter(|word| word.starts_with('w')) {
                let word = format!("{word}.");
                prop_assert!(!whole.contains(&word) || limited.contains(&word), "no {word} of {md:?}");
            }
        }
    }
}
