//! The cells of a row that starts at another byte than the table's header
//! have their own places (release 2, cells-without-leading-pipe).
//!
//! comrak 0.55 counted the columns of every row from where the header starts.

mod common;

use common::verify_table;
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, LinkKind, Span};
use pathlamp_text::TextStore;
use proptest::prelude::*;

const ENDINGS: [&str; 3] = ["\n", "\r\n", "\r"];

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn table(blocks: &[Block]) -> Option<&Block> {
    blocks.iter().find_map(|b| {
        if matches!(b.kind, BlockKind::Table { .. }) {
            Some(b)
        } else {
            table(&b.children)
        }
    })
}

fn sources<'m>(md: &'m str, spans: &[Span], out: &mut Vec<&'m str>) {
    for s in spans {
        out.push(&md[s.source.start.offset..s.source.end.offset]);
        sources(md, &s.children, out);
    }
}

/// With every line ending, the table of `md` has the cells `rows`, each
/// given as the sources of its spans, depth first.
fn check(md: &str, rows: &[&[&[&str]]]) {
    for end in ENDINGS {
        let md = md.replace('\n', end);
        let doc = parse_str(&md);
        let table = table(&doc.blocks).unwrap_or_else(|| panic!("no table: {md:?}"));
        let found: Vec<Vec<Vec<&str>>> = table
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| {
                        let mut out = Vec::new();
                        sources(&md, cell, &mut out);
                        out
                    })
                    .collect()
            })
            .collect();
        let expected: Vec<Vec<Vec<&str>>> = rows
            .iter()
            .map(|row| row.iter().map(|cell| cell.to_vec()).collect())
            .collect();
        assert_eq!(found, expected, "{md:?}");
        assert_eq!(verify_table(&doc, table), Ok(()), "{md:?}");
    }
}

const HEAD: &[&[&str]] = &[&["h"], &["i"]];
const BODY: &[&[&str]] = &[&["*b*", "b"], &["c"]];
const KL: &[&[&str]] = &[&["k ", "*l*", "l"], &["*m*", "m"]];

#[test]
fn rows_indented_more_or_less_than_the_header() {
    let body: &[&[&str]] = &[&["a ", "*c*", "c"], &["d"]];
    check("h | i\n--|--\n  a *c* | d\n", &[HEAD, body]);
    check("  h | i\n  --|--\na *c* | d\n", &[HEAD, body]);
    check(" | h | i |\n |---|---|\n| a *c* | d |\n", &[HEAD, body]);
    check("  h | i\n--|--\n*b*|c\n", &[HEAD, BODY]);
    check(
        "h | i\n--|--\n *b* | c\n   *b* | c\n*b* | c\n",
        &[HEAD, BODY, BODY, BODY],
    );
}

#[test]
fn rows_in_quotes_with_and_without_the_space_after_the_marker() {
    check("> h | i\n> --|--\n>k *l* | *m*\n", &[HEAD, KL]);
    check(">h | i\n>--|--\n> k *l* | *m*\n", &[HEAD, KL]);
    check("> | h | i |\n> |--|--|\n>| k *l* | *m* |\n", &[HEAD, KL]);
    check("> > h | i\n> > --|--\n>>*b* | c\n", &[HEAD, BODY]);
    check("> [!NOTE]\n> h | i\n> --|--\n>*b* | c\n", &[HEAD, BODY]);
}

#[test]
fn rows_in_lists() {
    check("- x\n\n   h | i\n  --|--\n\t*b* | c\n", &[HEAD, BODY]);
    check("- | h | i |\n  |--|--|\n\t| *b* | c |\n", &[HEAD, BODY]);
    check("- - h | i\n    --|--\n\t*b* | c\n", &[HEAD, BODY]);
    check(
        "-\th | i\n\t--|--\n\t*b* | c\n    *b* | c\n",
        &[HEAD, BODY, BODY],
    );
    check("> - h | i\n>   --|--\n>\t*b* | c\n", &[HEAD, BODY]);
    check("- > h | i\n  > --|--\n  >*b* | c\n", &[HEAD, BODY]);
}

#[test]
fn rows_in_footnotes() {
    check(
        "x[^1]\n\n[^1]: h | i\n    --|--\n    *b* | c\n",
        &[HEAD, BODY],
    );
    check(
        "x[^1]\n\n[^1]: | h | i |\n    |--|--|\n    | *b* | c |\n",
        &[HEAD, BODY],
    );
}

#[test]
fn rows_under_a_header_on_the_first_line_after_a_byte_order_mark() {
    for md in [
        "| h | i |\n|---|---|\n| *b* | c |\n",
        "h | i\n--|--\n*b* | c\n",
        "  h | i\n--|--\n*b* | c\n",
        "> h | i\n> --|--\n> *b* | c\n",
        "- h | i\n  --|--\n  *b* | c\n",
    ] {
        check(&format!("\u{feff}{md}"), &[HEAD, BODY]);
    }
    check(
        "\u{feff}[^1]: h | i\n    --|--\n    *b* | c\n\nx[^1]\n",
        &[HEAD, BODY],
    );
}

#[test]
fn escaped_pipes_in_a_row_that_starts_elsewhere() {
    let body: &[&[&str]] = &[&["\\| ", "*c*", "c"], &["d\\|e ", "*f*", "f"]];
    check("h | i\n--|--\n   \\| *c* | d\\|e *f*\n", &[HEAD, body]);
    check("  h | i\n--|--\n\\| *c* | d\\|e *f*\n", &[HEAD, body]);
    check(
        " | h | i |\n |--|--|\n| \\| *c* | d\\|e *f* |\n",
        &[HEAD, body],
    );
}

#[test]
fn wide_characters_in_a_row_that_starts_elsewhere() {
    check(
        "h | i\n--|--\n  日本 *c* | d *e*\n",
        &[HEAD, &[&["日本 ", "*c*", "c"], &["d ", "*e*", "e"]]],
    );
    check(
        "  h | i\n--|--\n日本 *c* | d *e*\n",
        &[HEAD, &[&["日本 ", "*c*", "c"], &["d ", "*e*", "e"]]],
    );
    check(
        "   h | i\n--|--\n日 | *b*\n|世 *a*|*b*\n",
        &[
            HEAD,
            &[&["日"], &["*b*", "b"]],
            &[&["世 ", "*a*", "a"], &["*b*", "b"]],
        ],
    );
}

/// comrak 0.55 took a lazy header line, which kept its indent, to start where
/// its block does.
#[test]
fn a_lazy_header_line_with_an_indent() {
    let head: &[&[&str]] = &[&["h ", "*x*", "x"], &["i"]];
    check("> para\n    h *x* | i\n> --|--\n> *b* | c\n", &[head, BODY]);
    check("> para\n\th *x* | i\n> --|--\n> *b* | c\n", &[head, BODY]);
    check("- para\n h *x* | i\n  --|--\n  *b* | c\n", &[head, BODY]);
}

#[test]
fn a_missing_cell_stays_empty() {
    check("  h | i\n--|--\n*a*\n", &[HEAD, &[&["*a*", "a"], &[]]]);
}

#[test]
fn links_in_a_row_that_starts_elsewhere_have_their_kinds() {
    let expected = [
        (LinkKind::Explicit, "u"),
        (LinkKind::Autolink, "http://a.b"),
        (LinkKind::Explicit, "p"),
        (LinkKind::Reference, "/y"),
        (LinkKind::Autolink, "http://www.a.com"),
        (LinkKind::Footnote, "1"),
    ];
    for end in ENDINGS {
        let md = "h | i\n--|--\n  [l](u) | <http://a.b>\n  ![i](p) | [r][y]\n  \
                  www.a.com | [^1]\n\n[y]: /y\n[^1]: n\n"
            .replace('\n', end);
        let doc = parse_str(&md);
        let found: Vec<_> = doc.links().map(|l| (l.kind, l.target.as_str())).collect();
        assert_eq!(found, expected, "{md:?}");
    }
}

// Properties.

const CELLS: &[&str] = &[
    "a",
    "*a*",
    "**b** c",
    "日本 *é*",
    "世",
    "`a\\|b`",
    "\\| *c*",
    "d\\|e *f*",
    "\\\\| *c*",
    "[l](u)",
    "[r][y] ~~s~~",
    "<http://a.b>",
    "www.a.com",
    "![i *e*](p)",
    "x <k a='1'>",
    "a &amp; *b*",
    "\\*a\\*",
];

/// The prefix of the first line, those a later line of the table can have,
/// and those a lazy line can have.
const CONTAINERS: &[(&str, &[&str], &[&str])] = &[
    ("", &["", " ", "  ", "   "], &["", "  "]),
    ("> ", &["> ", ">", ">   ", ">\t"], &["", " ", "    ", "\t"]),
    ("> > ", &["> > ", ">>", "> >   "], &["", "    "]),
    ("- ", &["  ", "   ", "     ", "\t"], &["", " "]),
    ("12. ", &["    ", "      ", "\t"], &["", "  "]),
    ("- - ", &["    ", "       ", "\t"], &["", " "]),
    ("> - ", &[">   ", ">     ", ">\t"], &["", "  "]),
    ("[^1]: ", &["    ", "      ", "\t"], &["", "  "]),
];

/// Every span of a cell with its kind, text, source and link.
fn shape(md: &str, spans: &[Span]) -> Vec<String> {
    let mut out = Vec::new();
    for s in spans {
        let source = &md[s.source.start.offset..s.source.end.offset];
        let link = s.link.as_ref().map(|l| (l.kind, &l.target));
        out.push(format!("{:?} {:?} {source:?} {link:?}", s.kind, s.text));
        out.extend(shape(md, &s.children));
    }
    out
}

/// The shape of `cell` in a table where nothing is indented.
fn plain(cell: &str) -> Vec<String> {
    let md = format!("| h |\n|---|\n| {cell} |\n\n[y]: /y\n");
    let doc = parse_str(&md);
    shape(&md, &table(&doc.blocks).expect("a table").rows[1][0])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn a_cell_is_the_same_wherever_its_row_starts(
        (first, later, lazy) in prop::sample::select(CONTAINERS),
        cells in prop::collection::vec(
            prop::collection::vec(prop::sample::select(CELLS), 2),
            2..5,
        ),
        picks in prop::collection::vec(any::<prop::sample::Index>(), 6),
        piped in any::<bool>(),
        mark in any::<bool>(),
        lazy_header in any::<bool>(),
        end in prop::sample::select(&ENDINGS[..]),
    ) {
        let row = |cells: &[&str]| {
            let row = cells.join(" | ");
            if piped { format!("| {row} |") } else { row }
        };
        let mut lines = Vec::new();
        // A line with a leading pipe is no lazy header.
        if lazy_header && !piped {
            lines.push(format!("{first}para"));
            lines.push(format!("{}{}", picks[0].get(lazy), row(&cells[0])));
        } else if first.is_empty() {
            lines.push(format!("{}{}", picks[0].get(later), row(&cells[0])));
        } else {
            lines.push(format!("{first}{}", row(&cells[0])));
        }
        let delimiter = if piped { "|--|--|" } else { "--|--" };
        lines.push(format!("{}{delimiter}", picks[1].get(later)));
        for (cells, pick) in cells[1..].iter().zip(&picks[2..]) {
            lines.push(format!("{}{}", pick.get(later), row(cells)));
        }
        lines.extend([" ", "[y]: /y", "", "x[^1]"].map(str::to_string));
        let mark = if mark { "\u{feff}" } else { "" };
        let md = format!("{mark}{}{end}", lines.join(end));
        let doc = parse_str(&md);
        let found = table(&doc.blocks);
        prop_assert!(found.is_some(), "no table: {:?}", md);
        let found = found.unwrap();
        prop_assert_eq!(found.rows.len(), cells.len(), "{:?}", md);
        for (spans, cells) in found.rows.iter().zip(&cells) {
            for (spans, cell) in spans.iter().zip(cells) {
                // The sources differ only in where they are.
                prop_assert_eq!(shape(&md, spans), plain(cell), "{:?}", md);
            }
        }
        let exact = verify_table(&doc, found);
        prop_assert!(exact.is_ok(), "{:?} in {:?}", exact, md);
    }
}
