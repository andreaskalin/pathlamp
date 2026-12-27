//! A pipe right after a backslash belongs to its table cell, whatever the
//! number of backslashes, as in GitHub's parser: the scanner of cells in
//! cmark-gfm takes `\|` for a part of the cell also when that backslash is
//! escaped itself. comrak ends the cell there after an even number.
//!
//! A `\|` is then a pipe, also in code, unless the backslash is escaped: such
//! a pair stays as it is written. (GitHub takes a backslash off there too.)

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;

fn parse_str(md: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(!doc.parse_failed, "{md:?}");
    doc
}

fn table(blocks: &[Block]) -> Option<&Block> {
    let is_table = |b: &&Block| matches!(b.kind, BlockKind::Table { .. });
    let inside = || blocks.iter().find_map(|b| table(&b.children));
    blocks.iter().find(is_table).or_else(inside)
}

/// Kind, text and source of every span, depth first.
type Shown = Vec<(SpanKind, String, String)>;

fn shown(md: &str, spans: &[Span]) -> Shown {
    let mut out = Vec::new();
    for s in spans {
        let source = md[s.source.start.offset..s.source.end.offset].to_string();
        out.push((s.kind, s.text.clone(), source));
        out.extend(shown(md, &s.children));
    }
    out
}

fn expected(spans: &[(SpanKind, &str, &str)]) -> Shown {
    let owned = |&(kind, text, source): &(SpanKind, &str, &str)| {
        (kind, text.to_string(), source.to_string())
    };
    spans.iter().map(owned).collect()
}

/// The rows of the table in `md`.
fn rows(md: &str) -> Vec<Vec<Shown>> {
    let doc = parse_str(md);
    let table = table(&doc.blocks).unwrap_or_else(|| panic!("no table: {md:?}"));
    let row = |row: &Vec<Vec<Span>>| row.iter().map(|cell| shown(md, cell)).collect();
    table.rows.iter().map(row).collect()
}

/// `cell`, the only one of its row, is shown as `spans`: in the body and in
/// the header, in blocks, and with every line ending.
fn check(cell: &str, spans: &[(SpanKind, &str, &str)]) {
    for (first, later) in [("", ""), ("> ", "> "), ("- ", "  "), ("1. - ", "\t ")] {
        for end in ["\n", "\r\n", "\r"] {
            let md = [
                format!("{first}| {cell} |"),
                format!("{later}|---|"),
                format!("{later}| {cell} |"),
                format!("{later}{cell}"),
            ]
            .join(end);
            let row = vec![expected(spans)];
            assert_eq!(rows(&md), [row.clone(), row.clone(), row], "{md:?}");
        }
    }
}

use SpanKind::{Code, Emphasis, Link, Strong, Text};

#[test]
fn the_rest_of_the_cell_is_shown() {
    check(r"c\\| d", &[(Text, r"c\| d", r"c\\| d")]);
    check(
        r"`x\\|y` z",
        &[(Code, r"x\\|y", r"`x\\|y`"), (Text, " z", " z")],
    );
    check(
        r"\\| *b* c",
        &[
            (Text, r"\| ", r"\\| "),
            (Emphasis, "", "*b*"),
            (Text, "b", "b"),
            (Text, " c", " c"),
        ],
    );
}

#[test]
fn one_to_five_backslashes_before_a_pipe() {
    for (cell, text, code) in [
        (r"a\|b", "a|b", "a|b"),
        (r"a\\|b", r"a\|b", r"a\\|b"),
        (r"a\\\|b", r"a\|b", r"a\\|b"),
        (r"a\\\\|b", r"a\\|b", r"a\\\\|b"),
        (r"a\\\\\|b", r"a\\|b", r"a\\\\|b"),
    ] {
        check(cell, &[(Text, text, cell)]);
        let cell = format!("`{cell}` **é**");
        check(
            &cell,
            &[
                (Code, code, cell.strip_suffix(" **é**").unwrap()),
                (Text, " ", " "),
                (Strong, "", "**é**"),
                (Text, "é", "é"),
            ],
        );
    }
}

#[test]
fn a_pipe_without_a_backslash_right_before_it_ends_the_cell() {
    let md = "| a | b |\n|---|---|\n| \\\\ | `c\\\\|d` | cut |\n";
    let row = [
        expected(&[(Text, r"\", r"\\")]),
        expected(&[(Code, r"c\\|d", r"`c\\|d`")]),
    ];
    assert_eq!(rows(md)[1], row);
}

/// The links of `md`: target and title.
fn links(md: &str) -> Vec<(String, Option<String>)> {
    let doc = parse_str(md);
    doc.links()
        .map(|l| (l.target.clone(), l.title.clone()))
        .collect()
}

#[test]
fn in_the_text_and_the_target_of_a_link() {
    let cell = r"[l\\|m](u\\|v 't\\|w') *n*";
    check(
        cell,
        &[
            (Link, "", r"[l\\|m](u\\|v 't\\|w')"),
            (Text, r"l\|m", r"l\\|m"),
            (Text, " ", " "),
            (Emphasis, "", "*n*"),
            (Text, "n", "n"),
        ],
    );
    let link = |target: &str, title: &str| (target.to_string(), Some(title.to_string()));
    let in_row = |cell: &str| format!("| h |\n|---|\n| {cell} |\n");
    assert_eq!(links(&in_row(cell)), [link(r"u\|v", r"t\|w")]);
    // The title of an image is its alt text.
    let image = r"![i\\|`j\\|`](u\\|v)";
    assert_eq!(links(&in_row(image)), [link(r"u\|v", r"i\|j\\|")]);
}

/// An autolink and a tag are as they are written.
#[test]
fn in_an_autolink_and_a_tag() {
    let cell = r"www.a.b/c\\|d <b c='\\|'>";
    check(
        cell,
        &[
            (Link, "", r"www.a.b/c\\|d"),
            (Text, r"www.a.b/c\\|d", r"www.a.b/c\\|d"),
            (Text, " ", " "),
            (Text, r"<b c='\\|'>", r"<b c='\\|'>"),
        ],
    );
    let md = format!("| h |\n|---|\n| {cell} |\n");
    assert_eq!(links(&md), [(r"http://www.a.b/c\\|d".to_string(), None)]);
}

/// The label of a reference is the one of its definition outside the table.
#[test]
fn in_the_label_of_a_reference() {
    let md = "| h |\n|---|\n| [a\\\\|b] |\n\n[a\\\\|b]: /u\n";
    assert_eq!(links(md), [("/u".to_string(), None)]);
}

#[test]
fn outside_a_table_it_is_as_it_was() {
    let md = "a\\\\|b `c\\\\|d`\n\n```x\\\\|y\n\\\\|\n```\n";
    let doc = parse_str(md);
    let spans = [(Text, r"a\|b ", r"a\\|b "), (Code, r"c\\|d", r"`c\\|d`")];
    assert_eq!(shown(md, &doc.blocks[0].spans), expected(&spans));
    let BlockKind::Code { lang, .. } = &doc.blocks[1].kind else {
        panic!("no code: {:?}", doc.blocks[1]);
    };
    assert_eq!(lang.as_deref(), Some(r"x\|y"));
}

#[test]
fn in_a_paragraph_right_above_a_table() {
    let md = "a\\\\|b *c*\n| h |\n|---|\n";
    let spans = [
        (Text, r"a\|b ", r"a\\|b "),
        (Emphasis, "", "*c*"),
        (Text, "c", "c"),
    ];
    assert_eq!(shown(md, &parse_str(md).blocks[0].spans), expected(&spans));
}

/// What stands for the pair while comrak reads the text is no character of
/// the text, not one written as an entity either.
#[test]
fn a_text_with_unusual_marks_keeps_them() {
    check(
        "\u{2e00}&#x2E01;&#11778;\\\\|",
        &[(
            Text,
            "\u{2e00}\u{2e01}\u{2e02}\\|",
            "\u{2e00}&#x2E01;&#11778;\\\\|",
        )],
    );
    // A text with all of them is left to comrak, which ends the cell.
    let all: String = ('\u{2e00}'..='\u{2e2e}').collect();
    let md = format!("| h |\n|---|\n| {all}\\\\| |\n");
    assert_eq!(rows(&md)[1][0][0].1, format!("{all}\\"));
}
