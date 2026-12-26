//! A record of very many fields over very many short records does not cost
//! columns times records: the cells of the parsed table are in proportion to
//! the file.

use pathlamp_model::{Block, Span};
use pathlamp_source::parse_table;
use pathlamp_text::TextStore;

/// Where the wide record is among the short ones.
#[derive(Clone, Copy, Debug)]
enum At {
    First,
    Middle,
    Last,
}

/// A record of `n` fields `wide` and `n` records of the one field `short`,
/// separated by `delimiter`: filled up, the table has about `n²` cells.
fn hostile(n: usize, at: At, delimiter: &str, wide: &str, short: &str) -> String {
    let before = match at {
        At::First => 0,
        At::Middle => n / 2,
        At::Last => n,
    };
    let record = vec![wide; n].join(delimiter);
    let line = format!("{short}\n");
    format!(
        "{}{record}\n{}",
        line.repeat(before),
        line.repeat(n - before)
    )
}

fn table(path: &str, text: &str) -> Block {
    let mut doc = parse_table(path, TextStore::from_bytes(text.as_bytes()));
    assert_eq!(doc.blocks.len(), 1);
    doc.blocks.remove(0)
}

fn text_of(cell: &[Span]) -> String {
    cell.iter().map(|s| s.text.as_str()).collect()
}

/// Ten cells a byte: a cell for each written field, of which there are at
/// most one for each byte, eight missing ones a byte at most, and a header
/// filled up to the widest record, which has a byte or more a column. The
/// hostile file of 4 kB has 250 when every record is filled up. The header
/// row is whole also when the widest record is not the first, and each of
/// the `2 * n` fields is in a cell.
#[track_caller]
fn assert_in_proportion(path: &str, text: &str, n: usize) {
    let table = table(path, text);
    let cells: usize = table.rows.iter().map(Vec::len).sum();
    let bound = 10 * text.len() + 100;
    assert!(
        cells <= bound,
        "{} bytes made {cells} cells (bound {bound})",
        text.len()
    );
    assert_eq!(table.rows.len(), n + 1);
    assert_eq!(table.rows[0].len(), n, "the header row");
    let shown = table
        .rows
        .iter()
        .flatten()
        .filter(|cell| matches!(text_of(cell).as_str(), "h" | "x"))
        .count();
    // A first record of one field is the header: every field is still there.
    assert_eq!(shown, 2 * n);
}

#[test]
fn a_wide_header_over_short_records_makes_cells_in_proportion_to_the_file() {
    for n in [1000, 2000] {
        assert_in_proportion("t.csv", &hostile(n, At::First, ",", "h", "x"), n);
    }
}

#[test]
fn the_same_with_the_wide_record_in_the_middle() {
    assert_in_proportion("t.csv", &hostile(1000, At::Middle, ",", "h", "x"), 1000);
}

#[test]
fn the_same_with_the_wide_record_last() {
    assert_in_proportion("t.csv", &hostile(1000, At::Last, ",", "h", "x"), 1000);
}

#[test]
fn the_same_with_tabs_crlf_quotes_and_a_byte_order_mark() {
    let tsv = hostile(1000, At::First, "\t", "h", "x");
    assert_in_proportion("t.tsv", &tsv, 1000);
    let csv = hostile(1000, At::Middle, ",", "h", "x");
    assert_in_proportion("t.csv", &csv.replace('\n', "\r\n"), 1000);
    let quoted = hostile(500, At::First, ",", "\"h\"", "\"x\"");
    assert_in_proportion("t.csv", &quoted, 500);
    assert_in_proportion("t.csv", &format!("\u{feff}{csv}"), 1000);
}
