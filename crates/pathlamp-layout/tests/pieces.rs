//! A long line is laid out in pieces (release 2, long-line-pieces; P98
//! in `docs/decisions.md`): a `line` block laid out as its source text
//! whose source is longer than [`PIECE_BYTES`] is cut into pieces, each
//! laid out on its own; every other block is one piece and is laid out
//! as before.
//!
//! Expected values are derived from the story: piece `k` of a line
//! starts at the first grapheme boundary at or after `k * PIECE_BYTES`
//! bytes into it; each piece wraps on its own (a short row at a seam, a
//! tab after a cut counts its stop from the cut); with wrapping off a
//! piece is one row. The properties are in `pieces_props.rs`, the cost
//! in `pieces_cost_budget.rs`.

mod pieces_common;

use pathlamp_data::{Kind, plan};
use pathlamp_layout::{
    BlockHeight, Cell, Glyphs, Layout, LayoutOptions, PIECE_BYTES, Piece, heights, heights_pieces,
    layout, layout_pieces, line_width,
};
use pathlamp_markdown::parse;
use pathlamp_model::{DirEntry, Document, EntryRole};
use pathlamp_text::{Pos, TextStore};
use pieces_common::{all_pieces, pieces, span_line_doc, text, text_doc, texts, token_doc};
use std::sync::Arc;

fn wrapping(wrap: bool) -> LayoutOptions {
    LayoutOptions {
        wrap_lines: wrap,
        ..LayoutOptions::default()
    }
}

fn pos(offset: usize, line: usize, col: usize) -> Pos {
    Pos { offset, line, col }
}

fn piece(block: usize, bytes: std::ops::Range<usize>, start: Pos, first: bool) -> Piece {
    Piece {
        block,
        bytes,
        start,
        first,
    }
}

/// The byte ranges of the pieces of `d`.
fn ranges(d: &Document) -> Vec<std::ops::Range<usize>> {
    let p = pieces(d, &LayoutOptions::default());
    all_pieces(d, &p).into_iter().map(|p| p.bytes).collect()
}

/// The source offsets each row of `l` starts and ends at.
fn sources(l: &Layout) -> Vec<(usize, usize)> {
    l.lines
        .iter()
        .map(|line| (line.source.start.offset, line.source.end.offset))
        .collect()
}

/// The length in bytes of each row's text.
fn lengths(l: &Layout) -> Vec<usize> {
    l.lines.iter().map(|line| text(line).len()).collect()
}

// ---------------------------------------------------------------------
// Criterion 1: the piece table.
// ---------------------------------------------------------------------

#[test]
fn the_piece_size_is_16_kib() {
    assert_eq!(PIECE_BYTES, 16 * 1024);
}

#[test]
fn a_line_of_piece_bytes_is_one_piece_and_one_byte_more_is_two() {
    let text = format!("{}\n{}", "a".repeat(16384), "b".repeat(16385));
    let d = text_doc(&text);
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(p.len(), 3);
    assert!(!p.is_empty());
    assert_eq!(
        all_pieces(&d, &p),
        [
            piece(0, 0..16384, pos(0, 1, 1), true),
            piece(1, 16385..32769, pos(16385, 2, 1), true),
            piece(1, 32769..32770, pos(32769, 2, 16385), false),
        ]
    );
    assert_eq!(p.piece(&d, 3), None);
    assert_eq!(p.of_block(0), 0..1);
    assert_eq!(p.of_block(1), 1..3);
}

#[test]
fn a_long_line_is_cut_every_piece_bytes_with_the_column_of_each_start() {
    let d = text_doc(&"a".repeat(40000));
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(
        all_pieces(&d, &p),
        [
            piece(0, 0..16384, pos(0, 1, 1), true),
            piece(0, 16384..32768, pos(16384, 1, 16385), false),
            piece(0, 32768..40000, pos(32768, 1, 32769), false),
        ]
    );
    assert_eq!(p.of_block(0), 0..3);
}

#[test]
fn a_cut_inside_a_character_moves_to_its_end() {
    // `é` is two bytes, 16383 and 16384.
    let d = text_doc(&format!("{}é{}", "a".repeat(16383), "b".repeat(100)));
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(
        all_pieces(&d, &p),
        [
            piece(0, 0..16385, pos(0, 1, 1), true),
            piece(0, 16385..16485, pos(16385, 1, 16385), false),
        ]
    );
}

#[test]
fn a_cut_inside_a_grapheme_moves_to_its_end() {
    // `e` at 16383 and the combining acute (two bytes) after it: one
    // grapheme, 16383 to 16386.
    let d = text_doc(&format!("{}e\u{301}{}", "a".repeat(16383), "b".repeat(10)));
    assert_eq!(ranges(&d), [0..16386, 16386..16396]);
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(p.piece(&d, 1).unwrap().start, pos(16386, 1, 16386));
}

#[test]
fn a_line_of_wide_characters_is_cut_after_a_whole_one() {
    // Three bytes each: the 5462nd starts at 16383 and ends at 16386.
    let d = text_doc(&"日".repeat(6000));
    assert_eq!(ranges(&d), [0..16386, 16386..18000]);
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(p.piece(&d, 1).unwrap().start, pos(16386, 1, 5463));
}

#[test]
fn a_grapheme_longer_than_a_piece_is_never_split_and_no_piece_is_empty() {
    // A letter with 20 000 combining marks: one grapheme of 40 001
    // bytes, from 100 to 40 101. The marks at 16 384 and 32 768 both
    // fall inside it.
    let text = format!(
        "{}e{}{}",
        "a".repeat(100),
        "\u{301}".repeat(20000),
        "z".repeat(10)
    );
    let d = text_doc(&text);
    assert_eq!(ranges(&d), [0..40101, 40101..40111]);
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(p.piece(&d, 1).unwrap().start, pos(40101, 1, 20102));
}

#[test]
fn lines_ended_by_crlf_and_a_lone_cr_are_cut_inside_their_text_only() {
    let text = format!("x\r\n{}\ry", "a".repeat(20000));
    let d = text_doc(&text);
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(
        all_pieces(&d, &p),
        [
            piece(0, 0..1, pos(0, 1, 1), true),
            piece(1, 3..16387, pos(3, 2, 1), true),
            piece(1, 16387..20003, pos(16387, 2, 16385), false),
            piece(2, 20004..20005, pos(20004, 3, 1), true),
        ]
    );
    assert_eq!(p.of_block(1), 1..3);
    assert_eq!(p.of_block(2), 3..4);
}

#[test]
fn the_piece_of_an_offset_is_the_last_that_starts_at_or_before_it() {
    let text = format!("x\r\n{}\ry", "a".repeat(20000));
    let d = text_doc(&text);
    let p = pieces(&d, &LayoutOptions::default());
    for (offset, want) in [
        (0, 0),
        (1, 0),
        (2, 0),
        (3, 1),
        (16386, 1),
        (16387, 2),
        (20002, 2),
        (20003, 2),
        (20004, 3),
        (20005, 3),
    ] {
        assert_eq!(p.of_offset(&d, offset), want, "offset {offset}");
    }
}

#[test]
fn a_source_line_of_token_spans_is_cut_as_a_text_line_is() {
    let text = format!("select 1;\n-- {}\n", "a".repeat(40000));
    assert_eq!(ranges(&token_doc(&text)), ranges(&text_doc(&text)));
    assert_eq!(
        ranges(&token_doc(&text)),
        [0..9, 10..16394, 16394..32778, 32778..40013]
    );
}

#[test]
fn an_empty_line_is_one_empty_piece() {
    let d = text_doc("");
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(all_pieces(&d, &p), [piece(0, 0..0, pos(0, 1, 1), true)]);
}

// ---------------------------------------------------------------------
// Criterion 2: laying out and measuring pieces.
// ---------------------------------------------------------------------

#[test]
fn with_wrapping_off_a_long_line_is_one_row_per_piece() {
    let d = text_doc(&"a".repeat(40000));
    let l = layout(&d, 80, &wrapping(false), Glyphs::Unicode);
    assert_eq!(lengths(&l), [16384, 16384, 7232]);
    assert_eq!(sources(&l), [(0, 16384), (16384, 32768), (32768, 40000)]);
    let ids: Vec<&str> = l.lines.iter().map(|line| line.block.as_str()).collect();
    assert_eq!(ids, ["b1", "b1", "b1"], "every row has the block's id");
}

#[test]
fn wrapped_each_piece_wraps_on_its_own_with_a_short_row_at_each_seam() {
    let d = text_doc(&"a".repeat(40000));
    let l = layout(&d, 1000, &wrapping(true), Glyphs::Unicode);
    let mut want = Vec::new();
    for (rows, last) in [(16, 384), (16, 384), (7, 232)] {
        want.extend(std::iter::repeat_n(1000, rows));
        want.push(last);
    }
    assert_eq!(lengths(&l), want);
    assert_eq!(l.lines[16].source.end.offset, 16384);
    assert_eq!(l.lines[17].source.start.offset, 16384);
}

#[test]
fn a_tab_after_a_cut_counts_its_stop_from_the_cut() {
    // `日` (two cells) and 16 381 letters: the tab is at byte 16 384,
    // the first of the second piece, at column 0 of its row.
    let text = format!("日{}\tz", "a".repeat(16381));
    let d = text_doc(&text);
    let options = LayoutOptions {
        tab_width: 4,
        wrap_lines: false,
        ..LayoutOptions::default()
    };
    let l = layout(&d, 80, &options, Glyphs::Unicode);
    assert_eq!(
        texts(&l),
        [format!("日{}", "a".repeat(16381)), "    z".to_string()]
    );
}

/// "short", a line of 40 000 letters (bytes 6 to 40 006: pieces at 6,
/// 16 390 and 32 774), "end".
fn three_lines() -> Document {
    text_doc(&format!("short\n{}\nend", "a".repeat(40000)))
}

#[test]
fn layout_pieces_lays_out_a_range_of_pieces_as_the_full_layout_has_them() {
    let d = three_lines();
    let options = wrapping(false);
    let p = pieces(&d, &options);
    assert_eq!(p.len(), 5);
    let full = layout(&d, 80, &options, Glyphs::Unicode);
    let one = layout_pieces(&d, &p, 80, &options, Glyphs::Unicode, 2..3, None);
    assert_eq!(lengths(&one), [16384]);
    assert_eq!(sources(&one), [(16390, 32774)]);
    assert_eq!(one.lines[0].block, "b2");
    let middle = layout_pieces(&d, &p, 80, &options, Glyphs::Unicode, 1..4, None);
    assert_eq!(middle.lines, full.lines[1..4]);
    let all = layout_pieces(&d, &p, 80, &options, Glyphs::Unicode, 0..p.len(), None);
    assert_eq!(all, full);
    let past = layout_pieces(&d, &p, 80, &options, Glyphs::Unicode, 4..9, None);
    assert_eq!(
        texts(&past),
        ["end"],
        "a range past the last piece is cut at it"
    );
}

#[test]
fn a_window_of_pieces_reuses_the_pieces_it_kept_from_the_previous_one() {
    let d = three_lines();
    for wrap in [false, true] {
        let options = wrapping(wrap);
        let p = pieces(&d, &options);
        let fresh = |range| layout_pieces(&d, &p, 50, &options, Glyphs::Unicode, range, None);
        // Kept inside the line: the previous window holds pieces 1 and
        // 2 of the line's three, the new one pieces 2 to 4.
        let previous = fresh(1..3);
        let next = layout_pieces(
            &d,
            &p,
            50,
            &options,
            Glyphs::Unicode,
            2..5,
            Some((&previous, 1..3)),
        );
        assert_eq!(next, fresh(2..5), "wrap {wrap}");
        // And back.
        let back = layout_pieces(
            &d,
            &p,
            50,
            &options,
            Glyphs::Unicode,
            0..2,
            Some((&next, 2..5)),
        );
        assert_eq!(back, fresh(0..2), "wrap {wrap}");
    }
    let options = wrapping(false);
    let p = pieces(&d, &options);
    let rows = layout_pieces(&d, &p, 50, &options, Glyphs::Unicode, 2..5, None);
    assert_eq!(lengths(&rows), [16384, 7232, 3]);
}

#[test]
fn heights_pieces_measures_each_piece() {
    let d = text_doc(&"a".repeat(40000));
    let p = pieces(&d, &LayoutOptions::default());
    let measure =
        |wrap: bool, range| heights_pieces(&d, &p, 1000, &wrapping(wrap), Glyphs::Unicode, range);
    let height = |height, first_text, widest| BlockHeight {
        height,
        first_text,
        heading_starts: Vec::new(),
        widest,
    };
    assert_eq!(
        measure(true, 0..3),
        [
            height(17, Some(0), 1000),
            height(17, None, 1000),
            height(8, None, 1000),
        ]
    );
    assert_eq!(
        measure(false, 0..3),
        [
            height(1, Some(0), 16384),
            height(1, None, 16384),
            height(1, None, 7232),
        ]
    );
    assert_eq!(measure(false, 1..2), [height(1, None, 16384)]);
    assert_eq!(measure(false, 2..9), [height(1, None, 7232)]);
}

#[test]
fn heights_pieces_measures_a_piece_that_is_not_printable_ascii() {
    let d = text_doc(&format!("日{}\tz", "a".repeat(16381)));
    let options = LayoutOptions {
        tab_width: 4,
        wrap_lines: false,
        ..LayoutOptions::default()
    };
    let p = pieces(&d, &options);
    let measured = heights_pieces(&d, &p, 80, &options, Glyphs::Unicode, 0..p.len());
    let widest: Vec<usize> = measured.iter().map(|h| h.widest).collect();
    assert_eq!(widest, [16383, 5]);
    let first: Vec<Option<usize>> = measured.iter().map(|h| h.first_text).collect();
    assert_eq!(first, [Some(0), None]);
}

/// Every kind of unit that is measured one way and laid out another if
/// the measure is not the layout's rule: tabs at every column, wide and
/// ambiguous characters, combining marks (also lone), zero-width,
/// emoji sequences, flags and odd runs of regional indicators, Hangul,
/// Indic conjuncts, controls, escapes, bidi.
const UNITS: &[&str] = &[
    "\t",
    "a\t",
    "ab\t",
    "abc\t",
    "日本",
    "±α§",
    "e\u{301}",
    "\u{301}",
    "\u{200b}",
    "😀",
    "👍🏽",
    "👨\u{200d}👩\u{200d}👧",
    "🇸🇪",
    "🇸🇪🇳",
    "\u{1100}\u{1161}\u{11a8}",
    "한국",
    "क्ष",
    "\u{94d}",
    "\x1b[31m",
    "\x1b",
    "\x7f",
    "\0",
    "\u{85}",
    "\u{202e}",
    "\u{feff}",
    "\u{fe0f}",
    "\u{ad}",
    "xyz ",
];

/// With wrapping off, each piece of a line of every kind of unit is
/// measured as its layout has it: one row, its width and the first
/// piece's `first_text`, for tab widths, ambiguous widths, glyph sets
/// and source documents.
#[test]
fn a_chopped_piece_of_every_kind_of_unit_is_measured_as_its_layout_has_it() {
    let mut line = String::new();
    let mut k = 0;
    while line.len() < 4 * PIECE_BYTES {
        line.push_str(UNITS[k % UNITS.len()]);
        line.push_str(UNITS[(k * 7 + 3) % UNITS.len()]);
        k += 1;
    }
    line.push_str("end");
    for d in [text_doc(&line), token_doc(&line)] {
        for tab_width in [1, 3, 4, 8] {
            for wide in [false, true] {
                for glyphs in [Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii] {
                    let mut o = LayoutOptions {
                        wrap_lines: false,
                        tab_width,
                        ..LayoutOptions::default()
                    };
                    if wide {
                        o.width.ambiguous = pathlamp_text::AmbiguousWidth::Wide;
                    }
                    let p = pieces(&d, &o);
                    assert!(p.len() >= 4);
                    let measured = heights_pieces(&d, &p, 80, &o, glyphs, 0..p.len());
                    for (i, h) in measured.iter().enumerate() {
                        let one = layout_pieces(&d, &p, 80, &o, glyphs, i..i + 1, None);
                        let at = format!("piece {i}, tab {tab_width}, wide {wide}, {glyphs:?}");
                        assert_eq!(h.height, 1, "{at}");
                        assert_eq!(one.lines.len(), 1, "{at}");
                        assert_eq!(h.widest, line_width(&one.lines[0], &o), "{at}");
                        assert_eq!(h.first_text, (i == 0).then_some(0), "{at}");
                        assert!(h.heading_starts.is_empty(), "{at}");
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------
// Criterion 3: positions and the map in a window inside a line.
// ---------------------------------------------------------------------

#[test]
fn the_rows_of_a_piece_have_the_positions_the_store_gives() {
    // Line 2 is bytes 6 to 18 006: the cut is at 6 + 16 386, after the
    // 5462nd character of the line.
    let d = text_doc(&format!("short\n{}", "日".repeat(6000)));
    let options = wrapping(false);
    let p = pieces(&d, &options);
    assert_eq!(p.len(), 3);
    let l = layout_pieces(&d, &p, 80, &options, Glyphs::Unicode, 2..3, None);
    assert_eq!(l.lines.len(), 1);
    assert_eq!(l.lines[0].source.start, pos(16392, 2, 5463));
    assert_eq!(l.lines[0].source.end, pos(18006, 2, 6001));
    let wrapped = layout_pieces(&d, &p, 7, &wrapping(true), Glyphs::Unicode, 2..3, None);
    // Three characters, six cells, a row.
    assert_eq!(wrapped.lines[1].source.start, pos(16401, 2, 5466));
}

#[test]
fn a_window_that_starts_and_ends_inside_a_line_maps_both_ways() {
    let d = text_doc(&"a".repeat(40000));
    let options = wrapping(false);
    let p = pieces(&d, &options);
    let l = layout_pieces(&d, &p, 80, &options, Glyphs::Unicode, 1..2, None);
    assert_eq!(l.map.to_cell(16384), Some(Cell { line: 0, col: 0 }));
    assert_eq!(l.map.to_cell(16484), Some(Cell { line: 0, col: 100 }));
    assert_eq!(l.map.to_source(Cell { line: 0, col: 5 }), Some(16389));
    assert_eq!(
        l.map.to_source(Cell {
            line: 0,
            col: 16383
        }),
        Some(32767)
    );
    assert_eq!(
        l.map.to_source(Cell {
            line: 0,
            col: 16384
        }),
        None
    );
}

// ---------------------------------------------------------------------
// Criterion 4: sanitising.
// ---------------------------------------------------------------------

#[test]
fn a_piece_that_starts_with_an_escape_sequence_shows_it_sanitised() {
    let d = text_doc(&format!(
        "{}\x1b[31mred\0\u{202e}\u{85}x",
        "a".repeat(16384)
    ));
    let options = wrapping(false);
    let p = pieces(&d, &options);
    let l = layout_pieces(&d, &p, 80, &options, Glyphs::Unicode, 1..2, None);
    assert_eq!(l.lines.len(), 1);
    let shown = text(&l.lines[0]);
    assert!(shown.contains("[31mred"), "{shown:?}");
    assert!(!shown.chars().any(char::is_control), "{shown:?}");
    assert!(!shown.contains('\u{202e}'), "{shown:?}");
    assert_eq!(pathlamp_text::sanitise(&shown), shown);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 0 }), Some(16384));
}

// ---------------------------------------------------------------------
// Criterion 6: blocks that are not cut are laid out as before.
// ---------------------------------------------------------------------

/// `d` has one piece per block, each the whole block, and its pieces
/// lay out as the whole document does.
fn one_piece_per_block(d: &Document, options: &LayoutOptions) {
    let p = pieces(d, options);
    let want: Vec<Piece> = d
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            piece(
                i,
                b.source.start.offset..b.source.end.offset,
                b.source.start,
                true,
            )
        })
        .collect();
    assert_eq!(all_pieces(d, &p), want);
    let full = layout(d, 60, options, Glyphs::Unicode);
    let all = layout_pieces(d, &p, 60, options, Glyphs::Unicode, 0..p.len(), None);
    assert_eq!(all, full);
    assert_eq!(
        heights_pieces(d, &p, 60, options, Glyphs::Unicode, 0..p.len()),
        heights(d, 60, options, Glyphs::Unicode).blocks
    );
}

#[test]
fn a_long_line_of_text_spans_is_not_cut() {
    let d = span_line_doc(&"a".repeat(40000));
    one_piece_per_block(&d, &wrapping(false));
    let l = layout(&d, 80, &wrapping(false), Glyphs::Unicode);
    assert_eq!(lengths(&l), [40000]);
}

#[test]
fn a_long_directory_entry_is_not_cut() {
    let mut d = text_doc(&"a".repeat(40000));
    d.blocks[0].entry = Some(DirEntry {
        role: EntryRole::File,
        depth: 0,
        expanded: false,
        hidden: false,
        error: None,
    });
    one_piece_per_block(&d, &wrapping(false));
    one_piece_per_block(&d, &wrapping(true));
}

#[test]
fn a_long_formatted_line_is_not_cut() {
    let json = format!("[{}1]", "1,".repeat(12000));
    let d = text_doc(&json);
    let options = LayoutOptions {
        format: Some(Arc::new(plan(&json, Kind::Json).expect("valid JSON"))),
        ..LayoutOptions::default()
    };
    one_piece_per_block(&d, &options);
    // Without the plan the same line is cut.
    let p = pieces(&d, &LayoutOptions::default());
    assert_eq!(p.len(), 2);
}

/// The table is one row, its header; one of more is cut between them
/// (`table_pieces.rs`).
#[test]
fn long_markdown_blocks_are_not_cut() {
    let long = "a".repeat(40000);
    let md = format!(
        "# Title\n\n{long}\n\n```\n{long}\n```\n\n| {long} |\n|---|\n\n<div>{long}</div>\n"
    );
    let d = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(d.blocks.len() >= 5);
    one_piece_per_block(&d, &wrapping(true));
    one_piece_per_block(&d, &wrapping(false));
}

#[test]
fn a_document_of_short_lines_has_one_piece_per_block() {
    let text = format!("one\n\ntwo\r\nthree\r{}\n日本\t", "b".repeat(PIECE_BYTES));
    for d in [text_doc(&text), token_doc(&text)] {
        one_piece_per_block(&d, &wrapping(true));
        one_piece_per_block(&d, &wrapping(false));
    }
}
