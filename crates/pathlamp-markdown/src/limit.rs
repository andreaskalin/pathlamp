//! What comrak is not given, because a small text of it takes very much memory
//! or time: more than [`MARKS`] marks on a line, and tables whose rows miss
//! more than [`MISSING_CELLS`] cells.
//!
//! comrak looks at all the `>` ahead again at each `>` of a line, and every
//! later line walks through all the blocks that are open. It fills every row
//! of a table up to the columns of the header, at about 170 bytes a cell; its
//! own limit on that never counts in 0.55.
//!
//! [`find`] looks at the text once, before comrak does. A text whose tables
//! miss too many cells is not given to comrak at all: it is shown as its
//! source. For a mark past the limit [`find`] gives the place of one byte that
//! has to be something else. That byte gets a stand-in ([`StandIns`]), a byte
//! that means nothing in markdown and that the text does not have, so all
//! lengths and places stay as they are, and what comrak makes of it is turned
//! back in the spans. Code and HTML are read from the source by their places,
//! and nothing is changed there.

use crate::prefix::Walk;
use pathlamp_model::{Document, Span};
use std::borrow::Cow;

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
/// versions, about 85 MB of its tree.
pub(crate) const MISSING_CELLS: usize = 500_000;

/// Lines that can be rows of one table: none of them but the first ends a
/// table before it. Every line after a delimiter row counts as a row of the
/// widest table so far.
#[derive(Debug, Default)]
struct Run {
    /// How many `>` each line starts with, as the rows of a table all have
    /// the same.
    quotes: usize,
    columns: usize,
}

/// Whether `doc`, a markdown document, is shown as its source because its
/// tables miss too many cells.
pub fn misses_too_many_cells(doc: &Document) -> bool {
    let from = doc.front_matter.map_or(0, |matter| matter.end.offset);
    find(&readable(doc.text.text()), from, MISSING_CELLS).is_none()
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

/// The first byte of each mark in `text` that is past the limit, from the byte
/// `from` on, the end of the front matter. `None` if the tables of the text
/// miss more than `most_missing` cells.
pub(crate) fn find(text: &str, from: usize, most_missing: usize) -> Option<Vec<usize>> {
    let mut marks = Vec::new();
    let (mut run, mut missing) = (Run::default(), 0_usize);
    let mut start = from;
    while start < text.len() {
        let rest = &text[start..];
        let line = &rest[..rest.find(['\n', '\r']).unwrap_or(rest.len())];
        let ending = &rest[line.len()..];
        let head = head(line, start == 0);
        if head.is_past {
            marks.push(start + head.end);
        }
        let row = &line[head.end..];
        // comrak can read the last line otherwise if it has no ending.
        let ends_table = !ending.is_empty()
            && (head.has_block || !head.is_past && starts_block(row))
            || row.is_empty() && !head.has_block;
        if ends_table || head.quotes != run.quotes {
            run = Run {
                quotes: head.quotes,
                columns: 0,
            };
        }
        let cells = cells(row);
        if cells > 1 && !head.is_past && is_delimiter(row) {
            run.columns = run.columns.max(cells);
        }
        missing = missing.saturating_add(run.columns.saturating_sub(cells));
        if missing > most_missing {
            return None;
        }
        start += line.len() + if ending.starts_with("\r\n") { 2 } else { 1 };
    }
    Some(marks)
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

/// How many cells `row` has if it is a row of a table, as comrak counts them:
/// a pipe with a backslash before it is always text.
fn cells(row: &str) -> usize {
    let row = row.trim_end_matches(TABLE_BLANKS);
    let bytes = row.strip_prefix('|').unwrap_or(row).as_bytes();
    let is_between = |&at: &usize| {
        bytes[at] == b'|' && at + 1 < bytes.len() && (at == 0 || bytes[at - 1] != b'\\')
    };
    1 + (0..bytes.len()).filter(is_between).count()
}

/// Whether `row`, a line without its marks, is made of the characters of the
/// row under the header of a table.
fn is_delimiter(row: &str) -> bool {
    let is_own = |c| matches!(c, '|' | '-' | ':') || TABLE_BLANKS.contains(&c);
    row.contains('-') && row.chars().all(is_own)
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
}

/// The marks at the start of `line`.
fn head(line: &str, is_first: bool) -> Head {
    let mut walk = Walk::new(line, if is_first { 1 } else { 2 });
    let mut head = Head {
        end: 0,
        is_past: false,
        quotes: 0,
        has_block: false,
    };
    let mut count = 0;
    // No thematic break starts before this byte.
    let mut no_break = 0;
    loop {
        let indent = walk.indent();
        walk.advance(indent);
        head.end = walk.at;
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
    /// Stand-ins for the bytes of `text` at `places`, one for each different
    /// byte. `None` if the text has too many of the candidates itself.
    pub(crate) fn new(text: &str, places: &[usize]) -> Option<Self> {
        if places.is_empty() {
            return Some(StandIns { pairs: Vec::new() });
        }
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

    /// `text` with the stand-ins for its bytes at `places`.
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
    use comrak::nodes::NodeValue;
    use pathlamp_model::{Block, BlockKind};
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
        "<p>",
        "<table ",
        "<details>W\n",
        "</div>\n",
        "<script\n",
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
    fn filled(md: &str) -> usize {
        let store = TextStore::from_bytes(md.as_bytes());
        let from = crate::blocks::blocks_within(&store, usize::MAX).front_matter;
        let from = from.map_or(0, |matter| matter.end.offset);
        let mut read = readable(md).into_owned();
        read.replace_range(..from, &" ".repeat(from));
        let marks = find(&read, from, usize::MAX).expect("no limit");
        let stand_ins = StandIns::new(&read, &marks).expect("a free character");
        let read = stand_ins.put_in(&read, &marks);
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

    /// What can be before the lines of a text.
    const STARTS: &[&str] = &[
        "",
        "",
        "\u{feff}",
        "---\na: b\n---\n",
        "\u{feff}---\n---\r\n",
    ];

    proptest! {
        /// With more cells missing than there may be, a text is one block of
        /// code with everything in it that is not front matter; otherwise it
        /// is what it is without a limit.
        #[test]
        fn a_text_past_the_limit_is_one_block_with_every_byte(
            start in prop::sample::select(STARTS),
            soup in soup(),
            most_missing in 0usize..30,
        ) {
            let md = format!("{start}{soup}");
            let store = TextStore::from_bytes(md.as_bytes());
            let parsed = crate::blocks::blocks_within(&store, most_missing);
            let whole = crate::blocks::blocks_within(&store, usize::MAX);
            prop_assert_eq!(parsed.front_matter, whole.front_matter);
            if parsed.blocks == whole.blocks {
                let filled = filled(&md);
                prop_assert!(filled <= most_missing, "{filled} in {md:?}");
                return Ok(());
            }
            let kind = BlockKind::Code { lang: None, fence: None };
            prop_assert_eq!(parsed.blocks.len(), 1, "{:?}", md);
            let block = &parsed.blocks[0];
            prop_assert_eq!(&block.kind, &kind);
            let from = parsed.front_matter.map_or(0, |matter| matter.end.offset);
            let before = &md[from..block.source.start.offset];
            prop_assert!(["", "\n", "\r\n", "\u{feff}"].contains(&before), "{before:?}");
            prop_assert!(md[block.source.end.offset..].trim().is_empty(), "{md:?}");
        }
    }
}
