//! The lines of a table that is text, as its document's tables miss too many
//! cells (`table_as_text.rs`), and those next to it: nothing is read as
//! markup that was in a cell, and the table ends where a table does.

use pathlamp_markdown::{has_table_as_text, parse};
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;

/// A table of 1 000 columns with 501 rows that miss 999 cells each, `first`
/// the first cell of its header.
fn table(first: &str) -> String {
    let (header, delimiter) = ("|h".repeat(999), "|-".repeat(1_000));
    format!("{first}{header}\n{delimiter}\n{}", "| x |\n".repeat(501))
}

fn parsed(md: &str) -> Document {
    parse("t.md", TextStore::from_bytes(md.as_bytes()))
}

fn text(spans: &[Span]) -> String {
    let own = |span: &Span| format!("{}{}", span.text, text(&span.children));
    spans.iter().map(own).collect()
}

fn source<'d>(doc: &'d Document, block: &Block) -> &'d str {
    &doc.text.text()[block.source.start.offset..block.source.end.offset]
}

/// The first block of `md` is a paragraph with `table` as it is written.
#[track_caller]
fn assert_written(doc: &Document, table: &str) {
    let block = &doc.blocks[0];
    assert_eq!(block.kind, BlockKind::Paragraph);
    assert!(source(doc, block) == table.trim_end(), "another source");
    assert!(text(&block.spans) == table.trim_end(), "another text");
    assert!(has_table_as_text(doc));
}

#[test]
fn a_row_of_one_dash_opens_no_table_in_it() {
    for odd in ["| - |", "|-|", ":-:", "-|"] {
        let rest = "| one | two | three |\n| four | [six](http://six.example) |\n";
        let md = format!("{}{odd}\n{rest}", table("|h"));
        let doc = parsed(&md);
        assert_eq!(doc.blocks.len(), 1, "{odd}");
        assert_written(&doc, &md);
    }
}

#[test]
fn a_line_under_it_makes_no_heading_of_it() {
    let table = table("|h");
    let doc = parsed(&format!("{table}---\n"));
    assert_written(&doc, &table);
    assert_eq!(doc.blocks[1].kind, BlockKind::Rule);
    // This is a row of the table.
    let md = format!("{table}===\n");
    let doc = parsed(&md);
    assert_eq!(doc.blocks.len(), 1);
    assert_written(&doc, &md);
}

#[test]
fn nothing_in_a_cell_is_read_with_another_cell() {
    for first in ["[h]:", "[a](u \"t", "`a", "<a b='", "\\|a *b*"] {
        let md = format!("{}|c'>|d`|e\")|\n", table(first));
        assert_written(&parsed(&md), &md);
    }
}

/// So its rows stay on lines of their own where the lines of a paragraph are
/// joined.
#[test]
fn its_line_endings_are_kept() {
    let doc = parsed(&table("|h"));
    let spans = &doc.blocks[0].spans;
    let breaks: Vec<_> = spans.iter().filter(|s| s.kind == SpanKind::Break).collect();
    assert_eq!(breaks.len(), 502);
    assert!(breaks.iter().all(|span| !span.is_soft_break()));
}

/// Lines that end a table are no rows of it that miss cells.
#[test]
fn lines_after_the_end_of_a_complete_table_do_not_count() {
    let table = format!(
        "{}\n{}\n{}\n",
        "|h".repeat(30),
        "|-".repeat(30),
        "|x".repeat(30)
    );
    let long = |line: &str| line.repeat(18_000);
    for after in [
        long("- item\n"),
        long("1. item\n"),
        long("# heading\n"),
        long("***\n"),
        long("> quote\n"),
        long("[^a]: note\n"),
        format!("```\n{}```\n", long("line\n")),
        format!("~~~ sh\n{}~~~\n", long("line\n")),
        format!("<!--\n{}-->\n", long("line\n")),
        format!("<pre>\n{}</pre>\n", long("line\n")),
        format!("<div>\n{}</div>\n", long("line\n")),
    ] {
        let doc = parsed(&format!("{table}{after}"));
        let start = &after[..8];
        assert!(
            matches!(doc.blocks[0].kind, BlockKind::Table { .. }),
            "{start:?}"
        );
        assert!(!has_table_as_text(&doc), "{start:?}");
        // In a quote, where the lines have marks as those of the table.
        let quoted = format!("{table}{after}").replace('\n', "\n> ");
        let doc = parsed(&format!("> {quoted}"));
        let first = &doc.blocks[0].children[0];
        assert!(
            matches!(first.kind, BlockKind::Table { .. }),
            "{start:?} quoted"
        );
    }
}
