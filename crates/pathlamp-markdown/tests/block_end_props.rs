//! Over random nested blocks, LF and CRLF: only blanks follow the end of a
//! block on its line, a block holds its children, and what comrak reads as
//! code is in the source of a code block.

use comrak::nodes::NodeValue;
use comrak::{Arena, Options};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// A block to write out. Its words are numbered as they are written, so
/// that each can be found again.
#[derive(Debug, Clone)]
enum Node {
    /// Its lines, spaces at their ends, and whether those after the first
    /// are lazy, without the prefixes of the containers.
    Paragraph(usize, bool, bool),
    Heading(&'static str),
    Indented(usize),
    Alert(Blocks),
    Rule(&'static str),
    /// The fence, its lines (`false` is a blank one) and whether it is
    /// closed.
    Fence(&'static str, Vec<bool>, bool),
    Html(bool),
    Table(usize),
    Quote(Blocks),
    Item(&'static str, Blocks),
    /// An item whose task marker is alone on its line: whether a blank
    /// line follows it, and then a link definition.
    EmptyTask(&'static str, bool, bool, Blocks),
    Footnote(Blocks),
}

/// Blocks, each with the number of blank lines after it.
type Blocks = Vec<(Node, usize)>;

/// Starts a line that gets no prefix.
const LAZY: char = '\u{1}';

#[derive(Default)]
struct Writer {
    words: usize,
    footnotes: usize,
}

impl Writer {
    fn word(&mut self) -> String {
        self.words += 1;
        format!("w{}", self.words)
    }

    fn blocks(&mut self, blocks: &Blocks) -> Vec<String> {
        let mut out = Vec::new();
        for (node, gap) in blocks {
            out.extend(self.node(node));
            out.extend(std::iter::repeat_n(String::new(), *gap));
        }
        out
    }

    fn node(&mut self, node: &Node) -> Vec<String> {
        match node {
            Node::Paragraph(lines, spaced, lazy) => {
                let tail = if *spaced { "  " } else { "" };
                let line = |i| {
                    let start = if *lazy && i > 0 {
                        LAZY.to_string()
                    } else {
                        String::new()
                    };
                    format!("{start}{}{tail}", self.word())
                };
                (0..*lines).map(line).collect()
            }
            Node::Heading("===") => vec![self.word(), "===".to_string()],
            Node::Heading(closing) => vec![format!("# {}{closing}", self.word())],
            Node::Indented(lines) => (0..*lines)
                .map(|_| format!("    {}", self.word()))
                .collect(),
            Node::Alert(inside) => {
                let mut out = vec!["> [!NOTE]".to_string()];
                out.extend(quoted(self.blocks(inside)));
                out
            }
            Node::Rule(rule) => vec![(*rule).to_string()],
            Node::Fence(fence, lines, closed) => {
                let mut out = vec![(*fence).to_string()];
                for &text in lines {
                    out.push(if text { self.word() } else { String::new() });
                }
                if *closed {
                    out.push((*fence).to_string());
                }
                out
            }
            Node::Html(false) => vec!["<div>".to_string(), self.word()],
            Node::Html(true) => vec!["<!--".to_string(), self.word(), "-->".to_string()],
            Node::Table(rows) => {
                let mut out = vec!["| a |".to_string(), "|---|".to_string()];
                out.extend((0..*rows).map(|_| format!("| {} |", self.word())));
                out
            }
            Node::Quote(inside) => quoted(self.blocks(inside)),
            Node::Item(marker, inside) => {
                let width = if marker.ends_with("] ") {
                    2
                } else {
                    marker.len()
                };
                let lines = self.blocks(inside);
                prefixed(marker, width, lines)
            }
            Node::EmptyTask(marker, blank, definition, inside) => {
                let width = marker.find('[').expect("a task marker");
                let mut lines = vec![String::new(); usize::from(*blank)];
                if *definition {
                    lines.push("[z]: /z".to_string());
                }
                lines.extend(self.blocks(inside));
                // The marker is the first line; all of `lines` are later.
                lines.insert(0, (*marker).to_string());
                prefixed("", width, lines)
            }
            Node::Footnote(inside) => {
                self.footnotes += 1;
                let marker = format!("[^f{}]: ", self.footnotes);
                let lines = self.blocks(inside);
                prefixed(&marker, 4, lines)
            }
        }
    }
}

/// `lines` with the marker of a quote.
fn quoted(lines: Vec<String>) -> Vec<String> {
    let line = |l: String| match l.as_str() {
        "" => ">".to_string(),
        l if l.starts_with(LAZY) => l.to_string(),
        l => format!("> {l}"),
    };
    lines.into_iter().map(line).collect()
}

/// `lines` with `marker` before the first and `indent` spaces before the
/// others that are not blank.
fn prefixed(marker: &str, indent: usize, lines: Vec<String>) -> Vec<String> {
    let line = |(i, l): (usize, String)| match (i, l.is_empty()) {
        (0, _) => format!("{marker}{l}"),
        (_, true) => l,
        (_, false) if l.starts_with(LAZY) => l,
        (_, false) => format!("{}{l}", " ".repeat(indent)),
    };
    lines.into_iter().enumerate().map(line).collect()
}

/// The markdown of `blocks`, with a paragraph first that names every
/// footnote.
fn write(blocks: &Blocks, end: &str) -> String {
    let mut writer = Writer::default();
    let mut lines = writer.blocks(blocks);
    if writer.footnotes > 0 {
        let names: String = (1..=writer.footnotes).map(|n| format!("[^f{n}]")).collect();
        lines.splice(0..0, [format!("r{names}"), String::new()]);
    }
    lines
        .iter()
        .map(|l| format!("{}{end}", l.trim_start_matches(LAZY)))
        .collect()
}

fn leaf() -> impl Strategy<Value = Node> {
    let rules = [
        "---", "***", "___", "* * *", "- - -", "***  ", "___\t", "----- ",
    ];
    let fences = ["```", "~~~", "```rs", "````"];
    prop_oneof![
        3 => (1..3usize, any::<bool>(), any::<bool>())
            .prop_map(|(lines, spaced, lazy)| Node::Paragraph(lines, spaced, lazy)),
        1 => prop::sample::select(vec!["", " #", " ##  ", "===", "  "]).prop_map(Node::Heading),
        1 => (1..3usize).prop_map(Node::Indented),
        3 => prop::sample::select(rules.to_vec()).prop_map(Node::Rule),
        4 => (
            prop::sample::select(fences.to_vec()),
            prop::collection::vec(prop::bool::weighted(0.7), 0..4),
            prop::bool::weighted(0.3),
        )
            .prop_map(|(fence, lines, closed)| Node::Fence(fence, lines, closed)),
        1 => any::<bool>().prop_map(Node::Html),
        1 => (0..3usize).prop_map(Node::Table),
    ]
}

fn blocks_of(node: impl Strategy<Value = Node>) -> impl Strategy<Value = Blocks> {
    let gap = prop_oneof![3 => Just(0usize), 4 => Just(1), 1 => Just(2)];
    prop::collection::vec((node, gap), 1..4)
}

fn document() -> impl Strategy<Value = Blocks> {
    let node = leaf().prop_recursive(3, 20, 3, |inner| {
        let markers = ["- ", "* ", "1. ", "10) ", "- [ ] ", "- [x] "];
        let alone = ["- [ ]", "* [x]", "1. [ ]", "10) [x]"];
        prop_oneof![
            2 => blocks_of(inner.clone()).prop_map(Node::Quote),
            4 => (prop::sample::select(markers.to_vec()), blocks_of(inner.clone()))
                .prop_map(|(marker, inside)| Node::Item(marker, inside)),
            2 => (
                prop::sample::select(alone.to_vec()),
                any::<bool>(),
                any::<bool>(),
                blocks_of(inner.clone()),
            )
                .prop_map(|(marker, blank, definition, inside)| {
                    Node::EmptyTask(marker, blank, definition, inside)
                }),
            1 => blocks_of(inner.clone()).prop_map(Node::Alert),
            1 => blocks_of(inner).prop_map(Node::Footnote),
        ]
    });
    blocks_of(node)
}

/// What is wrong with the ends of `blocks`, which are in `parent`.
///
/// No kind of block is excused from ending with its line: a heading's
/// closing `#`s and a fence's closing line are part of the block.
fn ends(md: &str, blocks: &[Block], parent: (usize, usize)) -> Result<(), String> {
    for b in blocks {
        let (start, end) = (b.source.start.offset, b.source.end.offset);
        if start < parent.0 || end > parent.1 {
            return Err(format!("{:?} {start}..{end} is not in {parent:?}", b.kind));
        }
        let rest = md[end..].split(['\n', '\r']).next().unwrap_or("");
        if !rest.trim().is_empty() {
            return Err(format!("{:?} {start}..{end} leaves {rest:?}", b.kind));
        }
        ends(md, &b.children, (start, end))?;
    }
    Ok(())
}

fn code_ranges(blocks: &[Block], out: &mut Vec<(usize, usize)>) {
    for b in blocks {
        if matches!(b.kind, BlockKind::Code { .. }) {
            out.push((b.source.start.offset, b.source.end.offset));
        }
        code_ranges(&b.children, out);
    }
}

/// The words that comrak, read apart from the parser under test, finds in
/// code blocks.
fn code_words(md: &str) -> Vec<String> {
    let mut o = Options::default();
    o.extension.strikethrough = true;
    o.extension.table = true;
    o.extension.tasklist = true;
    o.extension.footnotes = true;
    o.extension.alerts = true;
    o.parse.leave_footnote_definitions = true;
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, md, &o);
    let mut words = Vec::new();
    for node in root.descendants() {
        if let NodeValue::CodeBlock(c) = &node.data().value {
            let parts = c.literal.split(|c: char| !c.is_ascii_alphanumeric());
            let numbered = |w: &&str| w.starts_with('w') && w[1..].parse::<usize>().is_ok();
            words.extend(parts.filter(numbered).map(str::to_string));
        }
    }
    words
}

/// The place of the word `word` in `md`, and not of a longer one.
fn place(md: &str, word: &str) -> usize {
    md.match_indices(word)
        .map(|(at, _)| at)
        .find(|&at| !md[at + word.len()..].starts_with(|c: char| c.is_ascii_digit()))
        .expect("a written word")
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 1000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_block_ends_with_its_line_and_holds_its_children(
        blocks in document(),
        end in prop::sample::select(vec!["\n", "\r\n"]),
    ) {
        let md = write(&blocks, end);
        let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
        prop_assert!(!doc.parse_failed, "{:?}", md);
        if let Err(what) = ends(&md, &doc.blocks, (0, md.len())) {
            prop_assert!(false, "{what} in {md:?}");
        }
        let mut code = Vec::new();
        code_ranges(&doc.blocks, &mut code);
        for word in code_words(&md) {
            let at = place(&md, &word);
            prop_assert!(
                code.iter().any(|&(s, e)| s <= at && at + word.len() <= e),
                "{word} is in no code block {code:?} of {md:?}"
            );
        }
    }
}
