//! White space other than the blank, the tab and the line end in the label
//! of a footnote. comrak 1.4 panics when a definition whose label starts or
//! ends with it refers to itself.
//!
//! Such a label may be read as a footnote's or as text. Either way nothing
//! that is written is lost, and nothing is shown that is not written.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, DocumentKind, LinkKind, Span};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// Each with a letter that takes as many bytes.
const SPACES: [(char, char); 20] = [
    ('\u{b}', 'q'),
    ('\u{c}', 'q'),
    ('\u{85}', 'é'),
    ('\u{a0}', 'é'),
    ('\u{1680}', '語'),
    ('\u{2000}', '語'),
    ('\u{2001}', '語'),
    ('\u{2002}', '語'),
    ('\u{2003}', '語'),
    ('\u{2004}', '語'),
    ('\u{2005}', '語'),
    ('\u{2006}', '語'),
    ('\u{2007}', '語'),
    ('\u{2008}', '語'),
    ('\u{2009}', '語'),
    ('\u{200a}', '語'),
    ('\u{2028}', '語'),
    ('\u{2029}', '語'),
    ('\u{202f}', '語'),
    ('\u{205f}', '語'),
];
const WIDE: (char, char) = ('\u{3000}', '語');

fn spaces() -> impl Iterator<Item = (char, char)> {
    SPACES.into_iter().chain([WIDE])
}

/// Labels with the space `_`: at the start, the end, both, inside, alone.
const LABELS: [&str; 7] = ["_", "__", "_k1", "k1_", "_k1_", "k1_k2", "_k1_k2"];

/// Texts with the label `L`.
const TEXTS: [&str; 18] = [
    "[^L]:[^L]",
    "[^L]: [^L]\n",
    "[^L]: w1 [^L] w2\n",
    "[^L]: w1\n\n    w2 [^L]\n",
    "[^L]: w1\n\n    - w2 [^L]\n    > w3 [^L]\n",
    "w1[^L] w2\n\n[^L]: w3 [^L]\n",
    "[^L]: w1\n\nw2[^L]\n",
    "w1[^L]\n",
    "[^w1]: w2 [^L]\n\n[^L]: w3 [^w1]\n",
    "[^L]: w1 [^L]\n\n[^L]: w2 [^L]\n",
    "> [^L]:[^L]\n> w1\n",
    "> > [^L]: w1 *w2[^L]*\n\nw3[^L]\n",
    "- [^L]:[^L]\n- w1\n",
    "1. w1\n\n   [^L]: w2 [^L]\n",
    "| w1 |\n|---|\n| [^L]:[^L] |\n",
    "| w1[^L] |\n|---|\n| w2 [^L] |\n\n[^L]: w3 [^L]\n",
    "[^L]: w1\n\n    | w2 |\n    |---|\n    | [^L] |\n",
    "# w1 [^L]\n\n[^L]: # w2 [^L]\n",
];

fn parsed(md: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(!doc.parse_failed, "{md:?}");
    assert_eq!(doc.kind, DocumentKind::Markdown, "{md:?}");
    doc
}

fn spans(block: &Block) -> impl Iterator<Item = &Span> {
    block
        .spans
        .iter()
        .chain(block.rows.iter().flatten().flatten())
}

/// What there is to read in `blocks` of `md`: leaves, labels and code.
fn shown(md: &str, blocks: &[Block]) -> String {
    fn of_span(span: &Span, out: &mut String) {
        out.push_str(&span.text);
        span.children.iter().for_each(|child| of_span(child, out));
    }
    let mut out = String::new();
    for block in blocks {
        if let BlockKind::Footnote { label } = &block.kind {
            out.push_str(&format!("{label}\n"));
        }
        if let BlockKind::Code { .. } = &block.kind {
            out.push_str(&md[block.source.start.offset..block.source.end.offset]);
        }
        spans(block).for_each(|span| of_span(span, &mut out));
        out.push('\n');
        out.push_str(&shown(md, &block.children));
    }
    out
}

/// The words of `md`: `w` or `k` and a number.
fn words(md: &str) -> impl Iterator<Item = &str> {
    md.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| word.starts_with(['w', 'k']))
}

/// Nothing written is lost, and nothing is shown that is not written.
fn assert_whole(md: &str, doc: &Document) {
    let shown = shown(md, &doc.blocks);
    for word in words(md) {
        let times = |text: &str| words(text).filter(|w| *w == word).count();
        assert!(
            times(&shown) >= times(md),
            "{word} is lost from {md:?}: {shown:?}"
        );
    }
    let strange = shown.chars().find(|&c| c != '\n' && !md.contains(c));
    // comrak has one blank for the white space inside of a label.
    let strange = strange.filter(|&c| c != ' ');
    assert_eq!(strange, None, "{md:?}: {shown:?}");
}

/// Every block and span with its place, whatever the labels are; `from` is
/// `to` in the texts.
fn structure(blocks: &[Block], from: char, to: char) -> Vec<String> {
    fn of_span(span: &Span, depth: usize, swap: &dyn Fn(&str) -> String, out: &mut Vec<String>) {
        let link = span.link.as_ref().map(|link| match link.kind {
            LinkKind::Footnote => (String::new(), link.kind),
            _ => (swap(&link.target), link.kind),
        });
        let (at, text) = (span.source, swap(&span.text));
        out.push(format!(
            "{depth} {:?} {}..{} {text:?} {:?} {link:?}",
            span.kind, at.start.offset, at.end.offset, span.class
        ));
        for child in &span.children {
            of_span(child, depth + 1, swap, out);
        }
    }
    fn walk(blocks: &[Block], depth: usize, swap: &dyn Fn(&str) -> String, out: &mut Vec<String>) {
        for block in blocks {
            let kind = match &block.kind {
                BlockKind::Footnote { .. } => "footnote".to_owned(),
                BlockKind::Table { .. } => "table".to_owned(),
                kind => format!("{kind:?}"),
            };
            let at = block.source;
            out.push(format!(
                "{depth} {kind} {}..{}",
                at.start.offset, at.end.offset
            ));
            spans(block).for_each(|span| of_span(span, depth + 1, swap, out));
            walk(&block.children, depth + 1, swap, out);
        }
    }
    let mut out = Vec::new();
    let swap = |text: &str| text.replace(from, &to.to_string());
    walk(blocks, 0, &swap, &mut out);
    out
}

/// Whether `blocks` have a footnote or a reference to one whose source
/// has `label`.
fn is_footnote(md: &str, blocks: &[Block], label: &str) -> bool {
    let named = format!("[^{label}]");
    fn refers(span: &Span, named: &str) -> bool {
        span.link
            .as_ref()
            .is_some_and(|link| link.kind == LinkKind::Footnote)
            && span.text == named
            || span.children.iter().any(|child| refers(child, named))
    }
    blocks.iter().any(|block| {
        let definition = matches!(block.kind, BlockKind::Footnote { .. })
            && md[block.source.start.offset..].starts_with(&named);
        definition
            || spans(block).any(|span| refers(span, &named))
            || is_footnote(md, &block.children, label)
    })
}

/// `text` with its labels `label`, whose `_` is `space`: read as with a
/// letter in the place of the space, or the label is text.
fn check(text: &str, label: &str, (space, letter): (char, char)) {
    let with = |c: char| {
        let label = label.replace('_', &c.to_string());
        (text.replace('L', &label), label)
    };
    let (md, label) = with(space);
    let doc = parsed(&md);
    assert_whole(&md, &doc);
    if is_footnote(&md, &doc.blocks, &label) {
        let (plain, _) = with(letter);
        assert_eq!(
            structure(&doc.blocks, space, letter),
            structure(&parsed(&plain).blocks, space, letter),
            "{md:?}"
        );
    } else {
        let shown = shown(&md, &doc.blocks);
        let named = format!("[^{label}]");
        assert_eq!(
            shown.matches(&named).count(),
            md.matches(&named).count(),
            "{md:?}: {shown:?}"
        );
    }
}

#[test]
fn a_form_feed_and_a_vertical_tab_alone_are_shown_in_a_quote_a_list_and_a_table() {
    for pair in [('\u{b}', 'q'), ('\u{c}', 'q')] {
        for text in TEXTS {
            check(text, "_", pair);
        }
    }
}

#[test]
fn a_label_with_any_white_space_is_a_footnote_or_text_and_nothing_is_lost() {
    for pair in spaces() {
        for label in LABELS {
            for text in TEXTS {
                check(text, label, pair);
            }
        }
    }
}

/// White space in the text outside of labels stays what it is.
#[test]
fn white_space_outside_the_labels_is_left_alone_beside_such_a_footnote() {
    for (space, _) in spaces() {
        let before = format!(
            "{space}w1{space} *{space}w2* **w3{space}** `{space}w4{space}`\n\n\
             > w5{space}\n\n- {space}w6\n\n| {space}w7 |\n|---|\n| w8{space}{space} |\n\n\
             ```\n{space}w9\n```\n\n[w10{space}](w11 \"{space}\")\n\n# {space}w12{space}\n\n"
        );
        let alone = parsed(&before);
        for label in [format!("{space}k1"), format!("k1{space}")] {
            let md = format!("{before}[^{label}]: w13{space}[^{label}]\n");
            let doc = parsed(&md);
            let (first, _) = doc.blocks.split_at(alone.blocks.len());
            assert_eq!(first, alone.blocks, "{md:?}");
            assert!(
                shown(&md, &doc.blocks).contains(&format!("w13{space}")),
                "{md:?}"
            );
        }
    }
}

fn a_space() -> impl Strategy<Value = String> {
    let all: Vec<_> = spaces().map(|(space, _)| space.to_string()).collect();
    prop_oneof![
        3 => prop::sample::select(vec!["\u{b}".to_owned(), "\u{c}".to_owned()]),
        2 => prop::sample::select(all),
    ]
}

/// One of a few labels, so that some are defined and referred to.
fn a_label() -> impl Strategy<Value = String> {
    let part = || {
        prop_oneof![
            Just(String::new()),
            Just("k1".to_owned()),
            Just("k2".to_owned())
        ]
    };
    (part(), a_space(), part(), prop::bool::ANY).prop_map(|(before, space, after, twice)| {
        let last = if twice { space.as_str() } else { "" };
        format!("{before}{space}{after}{last}")
    })
}

/// A line of prefixes, words, white space, references and definitions. No
/// piece hides a word in markdown.
fn lines() -> impl Strategy<Value = String> {
    let labels = prop::collection::vec(a_label(), 1..3);
    let prefix = prop::sample::select(vec!["", "", "> ", "- ", "1. ", "    ", "# "]);
    let line = (
        prefix,
        prop::option::of(prop::sample::Index::arbitrary()),
        prop::collection::vec((0..4u8, any::<prop::sample::Index>(), a_space()), 0..5),
    );
    (labels, prop::collection::vec(line, 1..8)).prop_map(|(labels, lines)| {
        let mut md = String::new();
        let mut word = 0;
        for (prefix, defined, pieces) in lines {
            md.push_str(prefix);
            if let Some(index) = defined {
                md.push_str(&format!("[^{}]: ", index.get(&labels)));
            }
            for (what, index, space) in pieces {
                match what {
                    0 => md.push_str(&space),
                    1 => md.push_str(&format!("[^{}]", index.get(&labels))),
                    _ => {
                        word += 1;
                        md.push_str(&format!(" w{word}"));
                    }
                }
            }
            md.push('\n');
            if word % 3 == 0 {
                md.push('\n');
            }
        }
        md
    })
}

/// Pieces of markdown in any order, and bytes that are not UTF-8.
fn pieces() -> impl Strategy<Value = Vec<u8>> {
    let piece = prop::sample::select(vec![
        "[^",
        "]:",
        "]",
        "[",
        "[^a]",
        "[^a]:",
        " ",
        "\n",
        "\n\n",
        "\r\n",
        "\t",
        "a",
        "é",
        "> ",
        "- ",
        "1. ",
        "# ",
        "|",
        "|-|",
        "*",
        "**",
        "_",
        "~~",
        "`",
        "```",
        "\\",
        "&",
        ";",
        "<",
        ">",
        "<a>",
        "<!--",
        "(",
        ")",
        "![",
        "[a]: b",
        "---",
        "    ",
        "- [ ] ",
        "[!NOTE]",
        "\0",
        "http://a.b/",
        "a@b.c",
    ]);
    let label = (
        prop::sample::select(vec!["\u{b}", "\u{c}", "\u{a0}"]),
        prop::bool::ANY,
    );
    let piece = prop_oneof![
        6 => piece.prop_map(|piece| piece.as_bytes().to_vec()),
        2 => a_space().prop_map(String::into_bytes),
        3 => label.prop_map(|(space, defined)| {
            format!("[^{space}]{}", if defined { ":" } else { "" }).into_bytes()
        }),
        1 => any::<u8>().prop_map(|byte| vec![byte]),
    ];
    prop::collection::vec(piece, 0..30).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, ..ProptestConfig::default() })]

    #[test]
    fn random_lines_with_such_labels_are_parsed_and_lose_nothing(md in lines()) {
        assert_whole(&md, &parsed(&md));
    }

    #[test]
    fn random_pieces_with_such_white_space_are_parsed(bytes in pieces()) {
        let doc = parse("t.md", TextStore::from_bytes(&bytes));
        prop_assert!(!doc.parse_failed);
        prop_assert_eq!(doc.kind, DocumentKind::Markdown);
        prop_assert_eq!(doc.text.text(), String::from_utf8_lossy(&bytes));
    }
}
