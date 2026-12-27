//! A table that would take the cells a document's tables miss past 500 000 is
//! text, as it is written; the tables after it are tables.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span};
use pathlamp_text::TextStore;

/// `columns` columns and `rows` body rows `|row`.
fn table(columns: usize, rows: usize, row: &str) -> String {
    let (header, delimiter) = ("|h".repeat(columns), "|-".repeat(columns));
    format!(
        "{header}\n{delimiter}\n{}",
        format!("|{row}\n").repeat(rows)
    )
}

fn parsed(md: &str) -> Document {
    parse("t.md", TextStore::from_bytes(md.as_bytes()))
}

fn text(spans: &[Span]) -> String {
    let own = |span: &Span| format!("{}{}", span.text, text(&span.children));
    spans.iter().map(own).collect()
}

/// `block` is the text `md` in the source and shown as it is written.
#[track_caller]
fn assert_as_written(doc: &Document, block: &Block, md: &str) {
    assert_eq!(block.kind, BlockKind::Paragraph);
    let source = block.source.start.offset..block.source.end.offset;
    assert!(doc.text.text()[source] == *md.trim_end(), "another source");
    assert!(text(&block.spans) == md.trim_end(), "another text");
}

#[test]
fn a_table_past_the_limit_is_shown_as_it_is_written() {
    // 999 cells are missing in each row: 500 499.
    let md = table(1_000, 501, "x");
    let doc = parsed(&md);
    assert_eq!(doc.blocks.len(), 1);
    assert_as_written(&doc, &doc.blocks[0], &md);
}

#[test]
fn only_the_table_that_goes_past_the_limit_is_text() {
    let (first, small) = (table(1_000, 300, "x"), "|a|b|\n|-|-|\n|c|\n");
    let doc = parsed(&format!("{first}\n{first}\n{small}"));
    let is_table = |block: &Block| matches!(block.kind, BlockKind::Table { .. });
    let tables: Vec<bool> = doc.blocks.iter().map(is_table).collect();
    assert_eq!(tables, [true, false, true]);
    assert_as_written(&doc, &doc.blocks[1], &first);
}

/// A row that looks like the row under a header is a row of the table, and
/// does not hide how wide that is.
#[test]
fn rows_of_dashes_count_as_rows() {
    let md = table(1_000, 501, "-");
    let doc = parsed(&md);
    assert_as_written(&doc, &doc.blocks[0], &md);
}

/// Neither do marks past those that open blocks, which are text of a row.
#[test]
fn rows_that_start_with_marks_past_the_limit_count_as_rows() {
    let quotes = ">".repeat(16);
    let md = table(1_000, 501, "x").replace("|x", ">x");
    let quoted: String = md.lines().map(|l| format!("{quotes}{l}\n")).collect();
    let doc = parsed(&quoted);
    let mut block = &doc.blocks[0];
    while matches!(block.kind, BlockKind::Quote) {
        block = &block.children[0];
    }
    assert_eq!(block.kind, BlockKind::Paragraph);
    assert!(text(&block.spans) == md.trim_end(), "another text");
}
