//! Where a table is cut into pieces, by example (release 5,
//! table-rows-as-pieces, criteria 1 and 2): after 512 cells or 16 KiB of
//! source, but never inside a row; the header and its divider are in the
//! first piece, and a table that is one piece, or is in a list or a quote,
//! is not cut. The properties over any table are in `table_pieces_props.rs`,
//! the cost in `table_pieces_cost.rs`.

mod table_pieces_common;

use pathlamp_layout::{
    BlockMode, Glyphs, Layout, LayoutOptions, PIECE_BYTES, Piece, Pieces, TableStage, heights,
    heights_pieces, layout, layout_pieces, pieces, pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_model::Document;
use pathlamp_text::{AmbiguousWidth, TextStore};
use std::ops::Range;
use table_pieces_common::{check_cut, each_alone, rows_shown};

const WIDTH: usize = 80;
const GLYPHS: Glyphs = Glyphs::Unicode;

fn document(md: &str) -> Document {
    parse("t.md", TextStore::from_bytes(md.as_bytes()))
}

fn options() -> LayoutOptions {
    LayoutOptions::default()
}

fn cut(d: &Document) -> Pieces {
    pieces_with_tables(d, WIDTH, &options(), GLYPHS)
}

/// The markdown of a table: a header of `columns` cells and `rows` rows of
/// `row` in each cell.
fn table(columns: usize, rows: usize, row: &str) -> String {
    let line = |cell: &str| format!("|{}\n", format!(" {cell} |").repeat(columns));
    line("h") + &line("---") + &line(row).repeat(rows)
}

/// The rows of each piece of the top-level block `block` of `d`, the header
/// being row 0, checked by the rule for any table too.
fn rows(d: &Document, block: usize) -> Vec<Range<usize>> {
    let pieces = cut(d);
    let alone = each_alone(d, &pieces, WIDTH, &options(), GLYPHS);
    let of_block = alone[pieces.of_block(block)].iter();
    let rows: Vec<_> = of_block.filter_map(rows_shown).collect();
    assert_eq!(check_cut(d, &pieces, block, &rows), Ok(()), "{rows:?}");
    rows
}

/// The number of pieces of the top-level block `block`.
fn count(d: &Document, block: usize) -> usize {
    cut(d).of_block(block).len()
}

#[test]
fn a_table_is_cut_after_512_cells() {
    // Eight columns: 64 rows, the header one of them.
    assert_eq!(
        rows(&document(&table(8, 200, "x")), 0),
        [0..64, 64..128, 128..192, 192..201]
    );
    // Three do not divide 512: 170 rows are 510 cells.
    assert_eq!(rows(&document(&table(3, 200, "x")), 0), [0..170, 170..201]);
}

#[test]
fn a_table_of_512_cells_is_one_piece_and_one_row_more_is_two() {
    let d = document(&table(8, 63, "x"));
    assert_eq!(count(&d, 0), 1);
    let source = d.blocks[0].source;
    let whole = Piece {
        block: 0,
        bytes: source.start.offset..source.end.offset,
        start: source.start,
        first: true,
    };
    assert_eq!(cut(&d).piece(&d, 0), Some(whole));
    assert_eq!(rows(&document(&table(8, 64, "x")), 0), [0..64, 64..65]);
}

#[test]
fn a_table_of_few_wide_cells_is_cut_after_16_kib_of_source() {
    // A row is 1,000 bytes and some: sixteen fit.
    let d = document(&table(1, 40, &"word ".repeat(200)));
    assert_eq!(rows(&d, 0), [0..17, 17..33, 33..41]);
}

#[test]
fn a_row_longer_than_a_piece_is_one_of_its_own() {
    let wide = "word ".repeat(PIECE_BYTES / 5 + 9);
    let md = table(2, 3, "x") + &format!("| {wide} | x |\n") + "| x | x |\n| x | x |\n";
    assert_eq!(rows(&document(&md), 0), [0..4, 4..5, 5..7]);
    // Of more than 512 cells too, the header first.
    assert_eq!(rows(&document(&table(600, 2, "x")), 0), [0..1, 1..2, 2..3]);
    // A header alone is a table of one piece.
    assert_eq!(count(&document(&table(600, 0, "x")), 0), 1);
}

#[test]
fn the_header_and_its_divider_are_in_the_first_piece() {
    let d = document(&format!("words\n\n{}", table(600, 2, "x")));
    let pieces = cut(&d);
    let of_table = pieces.of_block(1);
    assert_eq!(of_table, 1..4);
    let alone = each_alone(&d, &pieces, WIDTH, &options(), GLYPHS);
    let rows = |laid: &Layout| laid.lines.iter().map(|line| line.row).collect::<Vec<_>>();
    // The spacing above, the header, the divider.
    assert_eq!(rows(&alone[1]), [None, Some(0), Some(0)]);
    assert!(alone[1].lines[2].runs[0].text.starts_with('─'));
    assert_eq!(rows(&alone[2]), [Some(1)]);
    assert_eq!(rows(&alone[3]), [Some(2)]);
}

#[test]
fn a_table_in_a_list_or_a_quote_is_not_cut() {
    let table = table(8, 200, "x");
    for (first, rest) in [("- ", "  "), ("> ", "> ")] {
        let md = first.to_string() + &table.trim_end().replace('\n', &format!("\n{rest}"));
        let d = document(&md);
        assert_eq!(d.blocks.len(), 1);
        assert_eq!(d.blocks[0].children.len(), 1);
        assert_eq!(count(&d, 0), 1, "in {first:?}");
    }
    assert_eq!(count(&document(&table), 0), 4, "alone");
}

/// The blocks around a cut table are pieces of their own, and each piece has
/// the place of its first row.
#[test]
fn each_piece_has_its_bytes_and_the_place_of_its_first_row() {
    let md = format!("# head\n\n{}\nwords\n", table(8, 100, "ab"));
    let d = document(&md);
    let pieces = cut(&d);
    assert_eq!(d.blocks.len(), 3);
    assert_eq!(pieces.len(), 4);
    let ranges = [pieces.of_block(0), pieces.of_block(1), pieces.of_block(2)];
    assert_eq!(ranges, [0..1, 1..3, 3..4]);
    let table = d.blocks[1].source;
    assert_eq!(table.start.offset, 8);
    // Row 64 is 65 lines under the header, which is on line 3. The header is
    // 34 bytes with its line ending, the divider 50, a row 42.
    let at = 8 + 34 + 50 + 63 * 42 + 2;
    assert_eq!(&md[at - 2..at + 2], "| ab");
    let first = Piece {
        block: 1,
        bytes: 8..at,
        start: table.start,
        first: true,
    };
    let start = d.text.offset_to_pos(at).unwrap();
    assert_eq!(start.line, 3 + 65);
    let second = Piece {
        block: 1,
        bytes: at..table.end.offset,
        start,
        first: false,
    };
    assert_eq!(pieces.piece(&d, 1), Some(first));
    assert_eq!(pieces.piece(&d, 2), Some(second));
    assert_eq!(pieces.piece(&d, 4), None);
}

#[test]
fn the_piece_of_an_offset_is_the_last_that_starts_at_or_before_it() {
    let d = document(&format!("# head\n\n{}\nwords\n", table(8, 200, "ab")));
    let pieces = cut(&d);
    assert_eq!(pieces.len(), 6);
    all_offsets(&d, &pieces);
}

/// Rows without text have the end of the row before as their source, so that
/// pieces of such rows start where the one before does: the last is found.
#[test]
fn of_pieces_that_start_at_one_offset_the_last_is_found() {
    let d = document(&(table(8, 80, "ab") + &table(8, 200, "")[34 + 50..] + "| ab |\n"));
    assert_eq!(d.blocks.len(), 1);
    let rows = rows(&d, 0);
    assert_eq!(rows, [0..64, 64..128, 128..192, 192..256, 256..282]);
    let pieces = cut(&d);
    let start = |i| pieces.piece(&d, i).unwrap().bytes.start;
    // The last row with text above them is in the second piece.
    let end = start(2);
    assert_eq!([start(3), start(4)], [end, end]);
    assert_eq!(pieces.piece(&d, 2).unwrap().bytes, end..end);
    assert_eq!(pieces.of_offset(&d, end), 4);
    assert_eq!(pieces.of_offset(&d, end - 1), 1);
    all_offsets(&d, &pieces);
    // Their lines are told apart by their rows, when a window reuses them.
    let lay = |window: Range<usize>, previous: Option<(&Layout, Range<usize>)>| {
        layout_pieces(&d, &pieces, WIDTH, &options(), GLYPHS, window, previous)
    };
    let previous = lay(1..4, None);
    for window in [2..3, 3..5, 0..5] {
        let laid = lay(window.clone(), Some((&previous, 1..4)));
        assert_eq!(laid, lay(window.clone(), None), "{window:?}");
    }
}

fn all_offsets(d: &Document, pieces: &Pieces) {
    let starts: Vec<usize> = (0..pieces.len())
        .map(|i| pieces.piece(d, i).unwrap().bytes.start)
        .collect();
    for offset in 0..=d.text.text().len() {
        let last = starts.partition_point(|&start| start <= offset);
        let want = last.saturating_sub(1);
        assert_eq!(pieces.of_offset(d, offset), want, "offset {offset}");
    }
}

/// A window far below the header has the entry of the table, as the full
/// layout has it, and so has one that reuses the lines of the window before,
/// whether or not that had the first piece.
#[test]
fn a_window_in_the_middle_of_a_table_has_its_entry_once() {
    // Too wide for the screen, so that it has a frozen part.
    let md = format!("{}\n{}", table(20, 200, "some words"), table(2, 2, "x"));
    let d = document(&md);
    let full = layout(&d, WIDTH, &options(), GLYPHS);
    assert_eq!(full.tables[0].stage, TableStage::Scroll);
    assert!(full.tables[0].frozen.is_some());
    let pieces = cut(&d);
    let of_table = pieces.of_block(0);
    assert_eq!(of_table.len(), 9, "the pieces of the first table");
    let lay = |window: Range<usize>, previous: Option<(&Layout, Range<usize>)>| {
        layout_pieces(&d, &pieces, WIDTH, &options(), GLYPHS, window, previous)
    };
    let middle = lay(4..6, None);
    assert_eq!(middle.tables, full.tables[..1]);
    for (before, window) in [(4..6, 5..7), (4..6, 4..5), (0..2, 1..9), (0..5, 6..8)] {
        let previous = lay(before.clone(), None);
        let laid = lay(window.clone(), Some((&previous, before.clone())));
        assert_eq!(laid.tables, full.tables[..1], "{window:?} after {before:?}");
        assert_eq!(laid, lay(window, None));
    }
    // With the start of the table under it, both.
    assert_eq!(lay(8..10, Some((&middle, 4..6))).tables, full.tables);
}

/// The pieces of a cut table are good for lines that are wrapped and not,
/// which changes at each sideways scroll.
#[test]
fn the_pieces_are_good_for_lines_wrapped_or_not() {
    let d = document(&table(8, 200, "some words"));
    let pieces = cut(&d);
    assert_eq!(pieces.len(), 4);
    for wrap_lines in [true, false] {
        let o = LayoutOptions {
            wrap_lines,
            ..options()
        };
        let laid = layout_pieces(&d, &pieces, WIDTH, &o, GLYPHS, 0..4, None);
        assert_eq!(laid, layout(&d, WIDTH, &o, GLYPHS));
        let measured = heights_pieces(&d, &pieces, WIDTH, &o, GLYPHS, 0..4);
        let height: usize = measured.iter().map(|piece| piece.height).sum();
        assert_eq!(height, heights(&d, WIDTH, &o, GLYPHS).blocks[0].height);
    }
}

/// The viewer's own pieces leave tables whole, and are good for any width
/// and options.
#[test]
fn the_pieces_without_tables_leave_a_table_whole() {
    let d = document(&table(8, 200, "some words"));
    let pieces = pieces(&d, &options());
    assert_eq!(pieces.len(), 1);
    let mut others = options();
    others.tab_width = 7;
    others.join_lines = false;
    others.width.ambiguous = AmbiguousWidth::Wide;
    let mode = ("b1".to_string(), BlockMode::Scroll);
    others.block_modes.extend([mode]);
    for (width, options, glyphs) in [
        (WIDTH, options(), GLYPHS),
        (30, options(), GLYPHS),
        (WIDTH, others, Glyphs::Ascii),
    ] {
        let laid = layout_pieces(&d, &pieces, width, &options, glyphs, 0..1, None);
        assert_eq!(laid, layout(&d, width, &options, glyphs));
        assert_eq!(
            heights_pieces(&d, &pieces, width, &options, glyphs, 0..1),
            heights(&d, width, &options, glyphs).blocks
        );
    }
}
