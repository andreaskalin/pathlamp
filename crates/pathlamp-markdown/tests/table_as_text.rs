//! A document whose tables miss more than 500 000 cells is shown as its
//! source: one block of code.

use pathlamp_markdown::parse;
use pathlamp_model::{BlockKind, Document};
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

/// The only block of `doc` is code with `md` in it, but for empty lines at
/// the end.
#[track_caller]
fn assert_source(doc: &Document, md: &str) {
    assert_eq!(doc.blocks.len(), 1);
    let block = &doc.blocks[0];
    let (lang, fence) = (None, None);
    assert_eq!(block.kind, BlockKind::Code { lang, fence });
    let source = block.source.start.offset..block.source.end.offset;
    assert!(doc.text.text()[source] == *md.trim_end(), "another source");
}

#[test]
fn a_document_that_misses_too_many_cells_is_its_source() {
    // 999 cells are missing in each row: 500 499.
    let md = table(1_000, 501, "x");
    for md in [
        md.clone(),
        format!("# head\n\n- a [link](u)\n\n{md}\n> end\n"),
        md.replace('\n', "\r\n"),
        format!("    indented\n{md}"),
    ] {
        assert_source(&parsed(&md), &md);
    }
}

/// No table of these is past the limit by itself.
#[test]
fn the_cells_of_all_tables_count_together() {
    let md = format!("{0}\n{0}\n|a|b|\n|-|-|\n|c|\n", table(1_000, 300, "x"));
    assert_source(&parsed(&md), &md);
}

#[test]
fn front_matter_and_a_byte_order_mark_are_not_in_it() {
    let md = table(1_000, 501, "x");
    let doc = parsed(&format!("---\na: b\n---\n{md}"));
    assert_source(&doc, &md);
    assert!(doc.front_matter.is_some());
    let doc = parsed(&format!("\u{feff}{md}"));
    assert_source(&doc, &md);
}

/// Rows that look like something else are rows still.
#[test]
fn rows_of_dashes_and_of_marks_past_the_limit_count() {
    let md = table(1_000, 501, "-");
    assert_source(&parsed(&md), &md);
    let quotes = ">".repeat(16);
    let md = table(1_000, 501, "x").replace("|x", ">x");
    let quoted: String = md.lines().map(|l| format!("{quotes}{l}\n")).collect();
    assert_source(&parsed(&quoted), &quoted);
}
