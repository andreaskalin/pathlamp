//! A header of very many columns over very many short rows does not cost
//! columns times rows: the cells of the parsed tables are in proportion to
//! the file.

use pathlamp_markdown::parse;
use pathlamp_model::Block;
use pathlamp_text::TextStore;

/// A header of as many columns as there are rows `|x`, in `bytes` bytes or
/// a few less: filled in, the table has about `bytes² / 49` cells.
fn hostile(bytes: usize) -> String {
    let n = bytes / 7;
    format!(
        "{}\n{}\n{}",
        "|h".repeat(n),
        "|-".repeat(n),
        "|x\n".repeat(n)
    )
}

/// `md` with `first` before its first line and `other` before the others.
fn inside(md: &str, first: &str, other: &str) -> String {
    md.split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| format!("{}{line}", if i == 0 { first } else { other }))
        .collect()
}

/// The cells of all tables in `blocks`.
fn cells(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|b| b.rows.iter().map(Vec::len).sum::<usize>() + cells(&b.children))
        .sum()
}

/// Four cells a byte and 50 000 besides: a table of ten columns whose rows
/// are all `|x` has under four cells a byte, and the hostile file of 8 kB
/// has sixty when every missing cell is filled in.
#[track_caller]
fn assert_in_proportion(md: &str) {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let (found, bound) = (cells(&doc.blocks), 4 * md.len() + 50_000);
    assert!(
        found <= bound,
        "{} bytes made {found} cells (bound {bound})",
        md.len()
    );
}

#[test]
fn a_wide_header_over_short_rows_makes_cells_in_proportion_to_the_file() {
    for bytes in [8 << 10, 16 << 10] {
        assert_in_proportion(&hostile(bytes));
    }
}

#[test]
fn the_same_in_a_quote_in_a_list_and_with_crlf() {
    let md = hostile(8 << 10);
    assert_in_proportion(&inside(&md, "> ", "> "));
    assert_in_proportion(&inside(&md, "- ", "  "));
    assert_in_proportion(&md.replace('\n', "\r\n"));
}
