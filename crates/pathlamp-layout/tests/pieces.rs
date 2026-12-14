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
    Glyphs, Layout, LayoutOptions, PIECE_BYTES, Piece, heights, heights_pieces, layout,
    layout_pieces, pieces,
};
use pathlamp_markdown::parse;
use pathlamp_model::{DirEntry, Document, EntryRole};
use pathlamp_text::{Pos, TextStore};
use pieces_common::{all_pieces, span_line_doc, text, text_doc, token_doc};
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

#[test]
fn long_markdown_blocks_are_not_cut() {
    let long = "a".repeat(40000);
    let md = format!(
        "# Title\n\n{long}\n\n```\n{long}\n```\n\n| a |\n|---|\n| {long} |\n\n<div>{long}</div>\n"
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
