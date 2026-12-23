//! The text comrak reads the inline nodes of a block from, and where its
//! bytes are in the source.
//!
//! comrak joins the lines of a paragraph or a setext heading without what the
//! blocks around it take off their start (see [`crate::prefix`]), takes the
//! link reference definitions at the start out, and parses the rest. In the
//! lines right above a table, which it splits off the table's header, it reads
//! `\|` as `|` first, as in a cell. It gives the place of a node as a line and
//! a column, and both can be wrong:
//!
//! * The line is counted: one on for each break, and for each line ending in
//!   a code span or a tag. The lines of the definitions are not counted, nor
//!   is a line ending in the `(...)` or the `[label]` that closes a link or
//!   an image.
//! * The column counts the bytes of the text from the start of the last line
//!   counted, over any line endings not counted since, on from the length of
//!   the prefix of the line it names. The end of a code span or a tag over
//!   lines is the exception: that is on from the prefix of the block's line
//!   with the number of line endings in it.
//! * The backslashes taken out above a table are not counted.
//!
//! So a place is known once the line in the text is known that each counted
//! line is. [`Joined::put_right`] finds those in one walk over the nodes, in
//! the order of the text. It needs no look at the text for it: each line
//! ending that comrak counts is in a node, and the next line counted is the
//! one after the line that this node is on. What is not counted need not be
//! found, so nothing in the text can be taken for it.

use crate::definitions::{closing_end, skip_spaces};
use comrak::Node;
use comrak::arena_tree::NodeEdge;
use comrak::nodes::{LineColumn, NodeValue, Sourcepos};

/// A node with its place in the source, and its content if it is a code span
/// that comrak has another one of.
type Place<'n> = (Node<'n>, Sourcepos, Option<String>);

/// The joined lines of a block.
#[derive(Debug, Default)]
pub(crate) struct Joined {
    /// The lines one after the other, with their line endings.
    pub(crate) text: String,
    /// The lines, those of definitions included.
    lines: Vec<Line>,
    /// How many lines the definitions take.
    definitions: usize,
    /// Whether comrak reads `\|` as `|` in it, as it does above a table.
    above_table: bool,
    /// The places in the text of the pipes that a backslash is taken out
    /// before.
    pipes: Vec<usize>,
}

#[derive(Debug)]
struct Line {
    /// Where it starts in the text.
    start: usize,
    /// The bytes of its prefix in the source.
    prefix: usize,
    /// The spaces at its start in the text that are not in the source.
    spaces: usize,
    /// How many backslashes are taken out of the lines before it.
    taken: usize,
}

impl Joined {
    /// The lines right above the header of a table, to be added.
    pub(crate) fn above_table() -> Self {
        Joined {
            above_table: true,
            ..Joined::default()
        }
    }

    /// Add a line, `rest` of which is behind a prefix of `prefix` bytes, with
    /// `spaces` before it that stand for the rest of a split tab.
    pub(crate) fn push(&mut self, prefix: usize, spaces: usize, rest: &str) {
        self.lines.push(Line {
            start: self.text.len(),
            prefix,
            spaces,
            taken: self.pipes.len(),
        });
        self.text.extend(std::iter::repeat_n(' ', spaces));
        if self.above_table {
            self.push_reduced(rest);
        } else {
            self.text.push_str(rest);
        }
    }

    /// Add `rest` to the text with each `\|` in it as `|`. A backslash that
    /// is escaped itself escapes nothing.
    fn push_reduced(&mut self, rest: &str) {
        let (mut from, mut escaping) = (0, false);
        for (at, byte) in rest.bytes().enumerate() {
            if escaping && byte == b'|' {
                self.text.push_str(&rest[from..at - 1]);
                self.pipes.push(self.text.len());
                from = at;
            }
            escaping = byte == b'\\' && !escaping;
        }
        self.text.push_str(&rest[from..]);
    }

    /// Take the first `lines` lines for definitions.
    pub(crate) fn define(&mut self, lines: usize) {
        self.definitions = lines;
    }

    /// Put the places of the nodes below `block`, which starts on line
    /// `first`, where they are in the source.
    ///
    /// `false`, with every place as comrak has it, if one of them does not fit
    /// the text: then the lines are not the ones comrak had.
    pub(crate) fn put_right(&self, block: Node<'_>, first: usize) -> bool {
        let Some(places) = self.places(block, first) else {
            return false;
        };
        for (node, place, code) in places {
            let mut ast = node.data_mut();
            ast.sourcepos = place;
            if let (NodeValue::Code(own), Some(code)) = (&mut ast.value, code) {
                own.literal = code;
            }
        }
        true
    }

    /// The places in the source of the nodes below `block`, or `None` if one
    /// that comrak reports does not fit the text ([`Joined::byte`] decides).
    ///
    /// comrak ends a link or an image at its destination, not at its `)`,
    /// when a line ending is between the two; it is made to end at the `)`.
    fn places<'n>(&self, block: Node<'n>, first: usize) -> Option<Vec<Place<'n>>> {
        let mut places = Vec::new();
        // The line of the text that each line comrak counts is.
        let mut counted = vec![self.definitions];
        // Where the text of a link is read up to: the end of the last node
        // in it, or of its `[`.
        let mut read = 0;
        for edge in block.traverse() {
            let (NodeEdge::Start(node) | NodeEdge::End(node)) = edge;
            if node.same_node(block) {
                continue;
            }
            let ast = node.data();
            let Sourcepos { start, end } = ast.sourcepos;
            let named = start.line.checked_sub(first)?;
            let from = self.byte(*counted.get(named)?, named, start.column.checked_sub(1)?)?;
            if let NodeEdge::Start(_) = edge {
                let opening = if matches!(ast.value, NodeValue::Image(_)) {
                    "!["
                } else {
                    "["
                };
                read = from + opening.len();
                continue;
            }
            let last = end.line.checked_sub(first)?;
            // The line of the text, and the one whose prefix is counted.
            let (line, prefixed) = match &ast.value {
                NodeValue::Code(_) | NodeValue::HtmlInline(_) if last > named => {
                    let (own, endings) = (self.line_of(from), last - named);
                    // As many lines as the block has, at the most.
                    self.lines.get(own.checked_add(endings)?)?;
                    counted.extend(own + 1..=own + endings);
                    (own + endings, endings)
                }
                _ => (*counted.get(last)?, last),
            };
            let mut to = self.byte(line, prefixed, end.column)?;
            match &ast.value {
                NodeValue::SoftBreak | NodeValue::LineBreak => {
                    counted.push(self.line_of(to.checked_sub(1)?) + 1);
                }
                NodeValue::Link(_) | NodeValue::Image(_) => {
                    to = self.link_end(read, to).unwrap_or(to);
                }
                _ => {}
            }
            read = to;
            let place = Sourcepos {
                start: self.place(from, first),
                end: self.place(to.checked_sub(1)?, first),
            };
            let code = match &ast.value {
                NodeValue::Code(code) if code.literal.contains('\r') => {
                    self.code(from, to, code.num_backticks)
                }
                _ => None,
            };
            places.push((node, place, code));
        }
        Some(places)
    }

    /// How many bytes of the text there are up to and with the one in
    /// `column` of line `line`, a column that counts the prefix of the line
    /// `named`. `None` if the text has no such lines or not as many bytes.
    ///
    /// It is not checked to lie between two characters: the text is only read
    /// by its bytes from there, and
    /// [`Ctx::on_characters`](crate::blocks::Ctx::on_characters) moves a
    /// place out of a character.
    fn byte(&self, line: usize, named: usize, column: usize) -> Option<usize> {
        let in_line = column.checked_sub(self.lines.get(named)?.prefix)?;
        let at = self.lines.get(line)?.start.checked_add(in_line)?;
        (at <= self.text.len()).then_some(at)
    }

    /// The index of the line the byte at `at` is on.
    fn line_of(&self, at: usize) -> usize {
        self.lines
            .partition_point(|line| line.start <= at)
            .saturating_sub(1)
    }

    /// The place in the source of the byte at `at`, in a block that starts
    /// on line `first`.
    fn place(&self, at: usize, first: usize) -> LineColumn {
        let index = self.line_of(at);
        let line = &self.lines[index];
        let taken = self.pipes.partition_point(|&pipe| pipe <= at) - line.taken;
        // A space that stands for a part of a tab is where the prefix ends.
        let column = (at - line.start).saturating_sub(line.spaces) + taken + 1;
        (first + index, line.prefix + column).into()
    }

    /// The content of the code span at `from..to`, between runs of `ticks`
    /// backticks. comrak keeps the `\r` of a CRLF, and then does not see
    /// that the content starts with a space to be stripped.
    fn code(&self, from: usize, to: usize, ticks: usize) -> Option<String> {
        let content = from.checked_add(ticks)?..to.checked_sub(ticks)?;
        let code = self.text.get(content)?;
        let code = code.replace("\r\n", " ").replace(['\r', '\n'], " ");
        let stripped = code.strip_prefix(' ').and_then(|c| c.strip_suffix(' '));
        let stripped = stripped.filter(|c| c.contains(|c| c != ' '));
        Some(stripped.map_or_else(|| code.clone(), str::to_string))
    }

    /// The end, after its `)`, of a link or an image that has its text read
    /// up to `read` and its destination end at `to`. `None` if `to` is its
    /// end.
    fn link_end(&self, read: usize, to: usize) -> Option<usize> {
        // A break ends before the blanks at the start of the next line.
        let close = skip_spaces(&self.text, read);
        if !self.text.as_bytes().get(close..)?.starts_with(b"](") {
            return None;
        }
        closing_end(&self.text, close + 1, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use comrak::Arena;
    use pathlamp_model::Span;
    use pathlamp_text::TextStore;

    /// The sources of the top spans of the first block in `md`.
    fn sources(md: &str) -> Vec<&str> {
        let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
        let source = |span: &Span| &md[span.source.start.offset..span.source.end.offset];
        doc.blocks[0].spans.iter().map(source).collect()
    }

    /// `md` is the link `link`, which spans lines or is followed by what
    /// looks like the rest of one, and ` *z*`.
    fn check(link: &str) {
        let md = format!("{link} *z*\n\n[r]: /r\n");
        assert_eq!(sources(&md), [link, " ", "*z*"], "{md:?}");
    }

    #[test]
    fn what_looks_like_the_closing_part_in_a_link_is_not_taken_for_it() {
        // In its text.
        check("[a `](\nu)` b](\nv\n)");
        check("[a \\](\nu) b](v\n)");
        check("[<a b='](u'> b](u\n)");
        // In its destination and its title.
        check("[a](<x](u>\n)");
        check("[a](u\n\"](u\n) \\\" )\")");
    }

    #[test]
    fn the_text_of_a_link_can_end_in_a_break_or_be_empty() {
        check("[a\n  ](u\n)");
        check("[a  \n\t](u\n)");
        check("[](u\n)");
        // The text keeps the indent of a lazy line.
        let doc = parse("t.md", TextStore::from_bytes(b"> [a\n  ](u\n)"));
        let link = &doc.blocks[0].children[0].spans[0];
        assert_eq!(link.source.end.offset, 12);
        check("![](\n)");
    }

    #[test]
    fn a_reference_does_not_reach_a_later_parenthesis() {
        for (md, link) in [
            ("[r]\n(u\n) *z*", "[r]"),
            ("[a][r]\n) *z*", "[a][r]"),
            ("[r](u\nv) *z*", "[r]"),
            ("[r](u\n\"t\"x) *z*", "[r]"),
        ] {
            let md = format!("{md}\n\n[r]: /r\n");
            let sources = sources(&md);
            assert_eq!((sources[0], *sources.last().unwrap()), (link, "*z*"));
        }
    }

    /// comrak takes the definitions out when it comes to the underline, but
    /// not their lines: all is on too early a line, the table too.
    #[test]
    fn an_underline_after_definitions_above_a_table_does_not_panic() {
        for md in [
            "[z]: /z\n=\na www.x.com\n| h |\n|---|\n",
            "[z]:\n/z\n--\n[b](\nu)\n| h |\n|---|\n",
        ] {
            assert!(!sources(md).is_empty());
        }
        // A lazy line is no underline: the definition is text.
        let md = "- [q]: /q\n===\n  [a](\n  u) *b*\n  | h |\n  |---|\n";
        let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
        let spans = &doc.blocks[0].children[0].children[0].spans;
        let last = spans.last().expect("spans").source;
        assert_eq!(&md[last.start.offset..last.end.offset], "*b*");
    }

    /// The places of the nodes of ``é *b* `c` `` / ``[d](u) <e>``, a paragraph
    /// on lines 3 and 4 behind prefixes of two bytes, once `spoil` has changed
    /// the place of node `index`, and what [`Joined::put_right`] makes of them.
    fn spoiled(index: usize, spoil: impl Fn(&mut Sourcepos)) -> [Vec<Sourcepos>; 2] {
        let arena = Arena::new();
        let md = "\n\n> \u{e9} *b* `c`\n> [d](u) <e>";
        let root = comrak::parse_document(&arena, md, &crate::options());
        let quote = root.first_child().expect("a quote");
        let block = quote.first_child().expect("a paragraph");
        let mut joined = Joined::default();
        joined.push(2, 0, "\u{e9} *b* `c`\n");
        joined.push(2, 0, "[d](u) <e>");
        let nodes: Vec<_> = block.descendants().skip(1).collect();
        spoil(&mut nodes[index].data_mut().sourcepos);
        let places = || nodes.iter().map(|node| node.data().sourcepos).collect();
        let before = places();
        joined.put_right(block, 3);
        [before, places()]
    }

    /// The whole block keeps comrak's places when one does not fit the text.
    #[test]
    fn places_that_do_not_fit_the_text_are_left_alone() {
        let nodes = spoiled(0, |_| ())[0].len();
        let far = usize::MAX;
        for index in 0..nodes {
            let spoils: [&dyn Fn(&mut Sourcepos); 9] = [
                &|sp| sp.start.line = 2,
                &|sp| sp.start.line = 0,
                &|sp| sp.start.line = 5,
                &|sp| sp.start.line = far,
                &|sp| sp.end.line = 2,
                &|sp| sp.end.line = far,
                &|sp| sp.start.column = 1,
                &|sp| sp.end.column = 1,
                &|sp| sp.end.column = far,
            ];
            for (i, spoil) in spoils.iter().enumerate() {
                let [before, after] = spoiled(index, spoil);
                assert_eq!(before, after, "node {index}, spoil {i}");
            }
        }
    }

    #[test]
    fn a_block_with_fewer_lines_than_comrak_counts_keeps_its_places() {
        let arena = Arena::new();
        let root = comrak::parse_document(&arena, "a\nb\n`c\nd`", &crate::options());
        let block = root.first_child().expect("a paragraph");
        for lines in 0..4 {
            let mut joined = Joined::default();
            for line in ["a\n", "b\n", "`c\n"].iter().take(lines) {
                joined.push(0, 0, line);
            }
            let places = || -> Vec<_> { block.descendants().map(|n| n.data().sourcepos).collect() };
            let before = places();
            joined.put_right(block, 1);
            assert_eq!(before, places(), "{lines} lines");
        }
    }

    /// comrak counts the `\|` as one byte, so the column it gives for the tag
    /// is in the `\u{65e5}` of the source.
    #[test]
    fn a_wide_character_after_an_escaped_pipe_above_a_table() {
        let md = "x\n\\|\u{65e5}<k\nl>\n| h |\n|---|\n";
        assert_eq!(sources(md).last(), Some(&"<k\nl>"));
    }

    #[test]
    fn the_backslashes_taken_out_above_a_table_are_counted_line_by_line() {
        let mut joined = Joined::above_table();
        joined.push(0, 0, "\\|a\\\\|\n");
        joined.push(1, 2, "\\|\\\\\\|b\n");
        assert_eq!(joined.text, "|a\\\\|\n  |\\\\|b\n");
        let column = |at| joined.place(at, 1).column;
        // The first line: the pipe and what follows it.
        assert_eq!([0, 1, 5].map(column), [2, 3, 7]);
        // The second: the rest of a tab, then `|`, `\\` and `|b`.
        assert_eq!([6, 7, 8, 9, 11, 12].map(column), [2, 2, 3, 4, 7, 8]);
    }

    #[test]
    fn a_code_span_with_crlf_is_read_as_with_lf() {
        let code = |text: &str, ticks| {
            let joined = Joined {
                text: text.to_string(),
                ..Joined::default()
            };
            joined.code(0, text.len(), ticks)
        };
        for (text, read) in [
            ("`\r\nb\r\n`", "b"),
            ("` \r\nb  `", " b "),
            ("`\r\nb`", " b"),
            ("` \r\n `", "   "),
            ("`\r\n`", " "),
            ("`\rb\n`", "b"),
        ] {
            assert_eq!(code(text, 1).as_deref(), Some(read), "{text:?}");
        }
        // A place that does not fit.
        assert_eq!(code("`\r\n`", 3), None);
        assert_eq!(code("`\r\n`", usize::MAX), None);
    }
}
