//! The cells of a delimited file that is filled up: ordinary files with short
//! and long records, sparse files whose empty fields are written, and where
//! each cell is in the source.

use pathlamp_model::{Block, BlockKind, Span};
use pathlamp_source::parse_table;
use pathlamp_text::TextStore;

fn table(path: &str, text: &str) -> Block {
    let mut doc = parse_table(path, TextStore::from_bytes(text.as_bytes()));
    assert_eq!(doc.blocks.len(), 1);
    doc.blocks.remove(0)
}

fn texts(table: &Block) -> Vec<Vec<String>> {
    let text = |cell: &Vec<Span>| cell.iter().map(|s| s.text.as_str()).collect();
    table
        .rows
        .iter()
        .map(|row| row.iter().map(text).collect())
        .collect()
}

/// The source of each cell as written, `""` for a cell without spans.
fn sources<'t>(text: &'t str, table: &Block) -> Vec<Vec<&'t str>> {
    let source = |cell: &Vec<Span>| {
        cell.first().map_or("", |span| {
            &text[span.source.start.offset..span.source.end.offset]
        })
    };
    table
        .rows
        .iter()
        .map(|row| row.iter().map(source).collect())
        .collect()
}

#[test]
fn every_row_of_an_ordinary_file_is_filled_up_to_the_widest() {
    let lf = "name,age,town\nann,31,Oslo,extra\nbob\n\ncy,,\n,52,\"a, b\"\n\"two\",7,Umeå\n";
    for text in [lf.to_string(), lf.replace('\n', "\r\n")] {
        let table = table("t.csv", &text);
        let rows = [
            ["name", "age", "town", ""],
            ["ann", "31", "Oslo", "extra"],
            ["bob", "", "", ""],
            ["cy", "", "", ""],
            ["", "52", "a, b", ""],
            ["two", "7", "Umeå", ""],
        ];
        assert_eq!(texts(&table), rows);
        assert_eq!(
            sources(&text, &table)[4..],
            [["", "52", "\"a, b\"", ""], ["\"two\"", "7", "Umeå", ""]]
        );
        let BlockKind::Table { widths, .. } = &table.kind else {
            panic!("no table: {table:?}");
        };
        assert_eq!(widths, &[4, 3, 4, 5]);
    }
}

/// With ten columns every record may be one field.
#[test]
fn many_short_records_under_ten_columns_are_filled_up() {
    let text = format!("a,b,c,d,e,f,g,h,i,j\n{}", "x\n".repeat(2000));
    let table = table("t.csv", &text);
    assert_eq!(table.rows.len(), 2001);
    assert!(table.rows.iter().all(|row| row.len() == 10));
}

/// Every empty field is written, with a byte of its own, so no cell is
/// missing however few have text: all of them are there.
#[test]
fn a_large_sparse_file_keeps_every_written_field() {
    let n = 300;
    for (path, delimiter) in [("t.csv", ","), ("t.tsv", "\t")] {
        let header = vec!["h"; n].join(delimiter);
        let record = format!("x{}\n", delimiter.repeat(n - 1));
        let text = format!("{header}\n{}", record.repeat(n));
        let table = table(path, &text);
        assert_eq!(table.rows.len(), n + 1);
        assert!(table.rows.iter().all(|row| row.len() == n), "{path}");
        assert!(n * (n + 1) <= text.len() + n);
        assert!(table.rows[1..].iter().all(|row| row[0][0].text == "x"));
    }
}

/// A wide header over short records: each field's cell has the source of the
/// field, and the table's reaches from the first field to the last.
#[test]
fn the_cells_of_a_wide_file_have_the_sources_of_their_fields() {
    let n = 250;
    let text = format!(
        "\u{feff}{}\r\n{}\"a,b\",y\r\n",
        vec!["h"; n].join(","),
        "x\r\n".repeat(n)
    );
    let table = table("t.csv", &text);
    let sources = sources(&text, &table);
    assert_eq!(sources.len(), n + 2);
    assert!(sources[0].iter().all(|&s| s == "h"));
    assert!(sources[1..=n].iter().all(|row| row[0] == "x"));
    assert_eq!(sources[n + 1][..2], ["\"a,b\"", "y"]);
    assert_eq!(table.source.start.offset, 3);
    assert_eq!(table.source.end.offset, text.len() - 2);
}
