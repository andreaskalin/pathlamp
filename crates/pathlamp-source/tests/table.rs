//! Delimited text to document: kind `table`, one `table` block whose rows
//! are the records, cells with exact source ranges.

use pathlamp_model::{Alignment, BlockKind, Document, DocumentKind, SpanKind};
use pathlamp_source::{is_table, parse_table};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn doc(path: &str, text: &str) -> Document {
    parse_table(path, TextStore::from_bytes(text.as_bytes()))
}

/// The plain text of each cell of each row.
fn grid(d: &Document) -> Vec<Vec<String>> {
    d.blocks[0]
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| cell.iter().map(|s| s.text.as_str()).collect())
                .collect()
        })
        .collect()
}

fn strings(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|r| r.iter().map(|c| c.to_string()).collect())
        .collect()
}

#[test]
fn csv_and_tsv_paths_are_tables_in_any_case() {
    for path in ["a.csv", "a.tsv", "DATA.CSV", "x/y.Tsv"] {
        assert!(is_table(path), "{path}");
    }
    for path in ["a.txt", "csv", "a.csv.bak", "a.rs", "a.md", ""] {
        assert!(!is_table(path), "{path}");
    }
}

#[test]
fn a_csv_file_is_a_document_of_kind_table_with_one_table_block() {
    let d = doc("data.csv", "name,age\nann,31\nbob,47\n");
    assert_eq!(d.kind, DocumentKind::Table);
    assert_eq!(d.path, "data.csv");
    assert_eq!(d.blocks.len(), 1);
    assert!(matches!(d.blocks[0].kind, BlockKind::Table { .. }));
    assert_eq!(d.blocks[0].id, "b1");
    assert_eq!(
        grid(&d),
        strings(&[&["name", "age"], &["ann", "31"], &["bob", "47"]])
    );
    assert_eq!(d.links().count(), 0);
}

#[test]
fn the_first_row_is_the_header_row() {
    let d = doc("data.csv", "h1,h2\nb1,b2\n");
    assert_eq!(d.blocks[0].rows[0][0][0].text, "h1");
    assert_eq!(d.blocks[0].rows.len(), 2);
}

#[test]
fn a_tsv_file_splits_on_tabs_and_keeps_commas() {
    let d = doc("data.tsv", "a,b\tc\n1\t2,3\n");
    assert_eq!(d.kind, DocumentKind::Table);
    assert_eq!(grid(&d), strings(&[&["a,b", "c"], &["1", "2,3"]]));
}

#[test]
fn a_csv_file_does_not_split_on_tabs() {
    let d = doc("data.csv", "a\tb,c\n");
    assert_eq!(grid(&d), strings(&[&["a\tb", "c"]]));
}

#[test]
fn a_quoted_field_with_a_comma_is_one_field() {
    let d = doc("data.csv", "k,v\n\"a,b\",c\n");
    assert_eq!(grid(&d), strings(&[&["k", "v"], &["a,b", "c"]]));
}

#[test]
fn quotes_are_removed_from_the_text_and_doubled_quotes_read_as_one() {
    let d = doc("data.csv", "\"say \"\"hi\"\"\",x\n");
    assert_eq!(grid(&d), strings(&[&["say \"hi\"", "x"]]));
}

#[test]
fn a_line_break_inside_a_quoted_field_shows_as_a_space() {
    let d = doc("data.csv", "a,b\n\"one\ntwo\r\nthree\",c\n");
    assert_eq!(grid(&d), strings(&[&["a", "b"], &["one two three", "c"]]));
    assert_eq!(d.blocks[0].rows.len(), 2);
}

#[test]
fn short_rows_are_padded_and_long_rows_extend_the_table() {
    let d = doc("data.csv", "a,b,c\n1\n1,2,3,4,5\n");
    assert_eq!(
        grid(&d),
        strings(&[
            &["a", "b", "c", "", ""],
            &["1", "", "", "", ""],
            &["1", "2", "3", "4", "5"],
        ])
    );
    let BlockKind::Table { alignments, widths } = &d.blocks[0].kind else {
        panic!("not a table");
    };
    assert_eq!(alignments, &vec![Alignment::None; 5]);
    assert_eq!(widths, &vec![1; 5]);
}

#[test]
fn empty_cells_have_no_spans() {
    let d = doc("data.csv", "a,,\"\"\n");
    let row = &d.blocks[0].rows[0];
    assert_eq!(row.len(), 3);
    assert!(row[1].is_empty() && row[2].is_empty());
}

#[test]
fn widths_are_the_display_width_of_the_widest_cell_per_column() {
    let d = doc("data.csv", "a,日本語\nlonger,x\n");
    let BlockKind::Table { widths, .. } = &d.blocks[0].kind else {
        panic!("not a table");
    };
    assert_eq!(widths, &[6, 6]);
}

#[test]
fn a_cell_range_covers_the_field_as_written_quotes_included() {
    let text = "a,b\n\"x,y\",z\n";
    let d = doc("data.csv", text);
    let cell = &d.blocks[0].rows[1][0][0];
    assert_eq!(cell.kind, SpanKind::Text);
    assert_eq!(cell.text, "x,y");
    assert_eq!(
        &text[cell.source.start.offset..cell.source.end.offset],
        "\"x,y\""
    );
    assert_eq!((cell.source.start.line, cell.source.start.col), (2, 1));
    assert_eq!((cell.source.end.line, cell.source.end.col), (2, 6));
}

#[test]
fn a_row_range_covers_its_record_without_the_terminator() {
    let text = "a,b\r\n1,2\n\"p\nq\",r";
    let d = doc("data.csv", text);
    let b = &d.blocks[0];
    assert_eq!(&text[b.source.start.offset..b.source.end.offset], text);
    assert_eq!((b.source.start.line, b.source.end.line), (1, 4));
}

#[test]
fn a_missing_final_newline_and_crlf_work() {
    let d = doc("data.csv", "a,b\r\n1,2");
    assert_eq!(grid(&d), strings(&[&["a", "b"], &["1", "2"]]));
}

#[test]
fn blank_lines_are_not_records() {
    let d = doc("data.csv", "a,b\n\n1,2\n\n");
    assert_eq!(grid(&d), strings(&[&["a", "b"], &["1", "2"]]));
}

#[test]
fn an_empty_file_is_a_table_document_without_blocks() {
    let d = doc("data.csv", "");
    assert_eq!(d.kind, DocumentKind::Table);
    assert!(d.blocks.is_empty());
}

#[test]
fn a_header_only_file_is_a_table_without_body_rows() {
    let d = doc("data.tsv", "a\tb");
    assert_eq!(d.blocks.len(), 1);
    assert_eq!(grid(&d), strings(&[&["a", "b"]]));
}

#[test]
fn an_unterminated_quote_still_parses_into_a_table_block() {
    let text = "a,b\n1,\"oops\n2,3\n";
    let d = doc("data.csv", text);
    assert_eq!(d.kind, DocumentKind::Table);
    assert_eq!(d.blocks.len(), 1);
    assert_eq!(d.blocks[0].rows.len(), 2);
    assert_eq!(d.blocks[0].rows[1][1][0].text, "oops 2,3 ");
    assert_eq!(d.blocks[0].source.end.offset, text.len());
}

#[test]
fn a_quote_in_the_middle_of_a_field_is_text() {
    let d = doc("data.csv", "ab\"cd,e\n");
    assert_eq!(grid(&d), strings(&[&["ab\"cd", "e"]]));
}

#[test]
fn text_after_a_closing_quote_does_not_lose_the_following_fields() {
    let d = doc("data.csv", "\"a\"b,c\n");
    assert_eq!(d.blocks[0].rows[0].len(), 2);
}

proptest! {
    /// Whatever the bytes: no panic, one table block (or none for no
    /// input), rows in order and apart, cells inside their rows, and an
    /// unquoted field reads as its source, also after byte order marks and
    /// blank lines.
    #[test]
    fn ranges_are_sound_for_any_text(
        text in "[\u{feff}\\r\\n]{0,4}[a-c,\"\\t \\r\\n日]{0,60}",
        tsv in any::<bool>(),
    ) {
        let d = doc(if tsv { "x.tsv" } else { "x.csv" }, &text);
        prop_assert_eq!(d.kind, DocumentKind::Table);
        prop_assert!(d.blocks.len() <= 1);
        let Some(block) = d.blocks.first() else {
            let blank = |c| matches!(c, '\r' | '\n' | '\u{feff}');
            prop_assert!(text.chars().all(blank), "{text:?}");
            return Ok(());
        };
        prop_assert!(block.source.end.offset <= text.len());
        let width = block.rows[0].len();
        let mut at = block.source.start.offset;
        for row in &block.rows {
            prop_assert_eq!(row.len(), width);
            for s in row.iter().flatten() {
                prop_assert!(s.source.start.offset >= at);
                prop_assert!(s.source.start.offset <= s.source.end.offset);
                prop_assert!(s.source.end.offset <= block.source.end.offset);
                at = s.source.end.offset;
            }
        }
        for s in d.blocks[0].rows.iter().flatten().flatten() {
            let slice = &text[s.source.start.offset..s.source.end.offset];
            prop_assert!(!s.text.is_empty());
            prop_assert_eq!(d.text.offset_to_pos(s.source.start.offset).unwrap(), s.source.start);
            prop_assert_eq!(d.text.offset_to_pos(s.source.end.offset).unwrap(), s.source.end);
            if !slice.contains(['"', '\r', '\n']) {
                prop_assert_eq!(&s.text, slice);
            }
        }
    }
}

/// Release 2, front-matter-after-bom: spreadsheets write CSV with a byte
/// order mark, which is no part of the first field.
#[test]
fn a_byte_order_mark_is_no_part_of_the_first_field() {
    for (text, first) in [
        ("\u{feff}name,n\r\nx,1\r\n", "name"),
        ("\u{feff}\"a,b\",n\r\nx,1\r\n", "a,b"),
    ] {
        let d = doc("t.csv", text);
        assert_eq!(grid(&d), strings(&[&[first, "n"], &["x", "1"]]), "{text:?}");
        let cell = d.blocks[0].rows[0][0][0].source;
        assert_eq!(cell.start.offset, 3, "{text:?}");
    }
}
