//! The height pass and the window over a formatted document (code 6,
//! format-json-layout, criterion 5): `heights` and `heights_pieces` give
//! every block what `layout` gives it (its lines, the first with text,
//! the widest) at several widths, wrapped and chopped, and
//! `layout_pieces` over a range of blocks (a formatted line is one
//! piece) equals that range of the full layout. The fast path of the height pass, which reads a printable
//! ASCII line's height off its bytes, must count the plan's rows
//! instead, or the viewer's window and its lines disagree.

mod format_common;

use std::sync::Arc;

use format_common::*;
use pathlamp_data::{Kind, Plan};
use pathlamp_layout::{
    BlockHeight, Glyphs, Layout, LayoutOptions, heights, heights_pieces, layout, layout_pieces,
    pieces_with_tables,
};
use pathlamp_model::Document;
use pathlamp_text::width_of;
use proptest::prelude::*;

/// What the full layout gives each top-level block of `d`: its lines
/// are those whose top-level block id is the block's, consecutive.
fn expected(d: &Document, l: &Layout, options: &LayoutOptions) -> Vec<BlockHeight> {
    let top = |i: usize| l.lines[i].block.split('.').next().unwrap_or("").to_string();
    let mut next = 0;
    let blocks = d
        .blocks
        .iter()
        .map(|block| {
            let start = next;
            while next < l.lines.len() && top(next) == block.id {
                next += 1;
            }
            let lines = &l.lines[start..next];
            BlockHeight {
                height: lines.len(),
                first_text: lines
                    .iter()
                    .position(|line| line.runs.iter().any(|run| !run.text.is_empty())),
                heading_starts: Vec::new(),
                widest: lines
                    .iter()
                    .map(|line| {
                        line.runs
                            .iter()
                            .map(|run| width_of(&run.text, options.width))
                            .sum()
                    })
                    .max()
                    .unwrap_or(0),
            }
        })
        .collect();
    assert_eq!(next, l.lines.len(), "every line is of a block, in order");
    blocks
}

/// How many lines the layout of `d` has chopped: the plan's rows, and
/// for JSON Lines one blank row between records.
fn row_lines(p: &Plan, d: &Document) -> usize {
    let rows = rows_by_block(p, d).len();
    match p.kind() {
        Kind::Json | Kind::Xml => rows,
        Kind::JsonLines => rows + d.blocks.len().saturating_sub(1),
    }
}

#[test]
fn a_one_line_document_measures_as_its_rows() {
    let text = r#"{"a":1,"b":[2,3]}"#;
    let p = plan_of(text, Kind::Json);
    let d = text_doc(text);
    for wrap in [true, false] {
        let options = formatted(&p, wrap);
        let h = heights(&d, 80, &options, Glyphs::Unicode);
        assert_eq!(h.blocks.len(), 1);
        assert_eq!(h.blocks[0].height, 7, "wrap {wrap}");
        assert_eq!(h.blocks[0].widest, r#"  "a": 1,"#.len());
        let l = layout(&d, 80, &options, Glyphs::Unicode);
        assert_eq!(l.lines.len(), 7);
    }
}

#[test]
fn a_narrow_width_measures_the_hanging_rows() {
    let text = r#"{"a":{"b":"0123456789abcdef"}}"#;
    let p = plan_of(text, Kind::Json);
    let d = text_doc(text);
    let options = formatted(&p, true);
    let h = heights(&d, 10, &options, Glyphs::Unicode);
    assert_eq!(h.blocks[0].height, 8);
    assert_eq!(h.blocks[0].widest, 10);
}

fn check(text: &str, kind: Kind, width: usize, wrap: bool, tokens: bool, cut: (usize, usize)) {
    let p: Arc<Plan> = plan_of(text, kind);
    let d = doc(text, tokens);
    let options = formatted(&p, wrap);
    let l = layout(&d, width, &options, Glyphs::Unicode);
    if !wrap {
        assert_eq!(
            l.lines.len(),
            row_lines(&p, &d),
            "the layout is the plan's rows"
        );
    }
    let want = expected(&d, &l, &options);
    let h = heights(&d, width, &options, Glyphs::Unicode);
    assert_eq!(h.blocks, want, "heights at width {width}, wrap {wrap}");

    let n = d.blocks.len();
    let (a, b) = (cut.0 % (n + 1), cut.1 % (n + 1));
    let range = a.min(b)..a.max(b);
    let table = pieces_with_tables(&d, width, &options, Glyphs::Unicode);
    assert_eq!(table.len(), n, "a formatted line is one piece");
    let part = heights_pieces(&d, &table, width, &options, Glyphs::Unicode, range.clone());
    assert_eq!(
        part,
        want[range.clone()].to_vec(),
        "heights_pieces {range:?}"
    );

    let window = layout_pieces(
        &d,
        &table,
        width,
        &options,
        Glyphs::Unicode,
        range.clone(),
        None,
    );
    let first: usize = want[..range.start].iter().map(|b| b.height).sum();
    let count: usize = want[range.clone()].iter().map(|b| b.height).sum();
    assert_eq!(
        window.lines,
        l.lines[first..first + count].to_vec(),
        "window {range:?}"
    );
    for i in 0..count {
        let got: Vec<_> = window.map.units(i).collect();
        let full: Vec<_> = l.map.units(first + i).collect();
        assert_eq!(got, full, "units of window line {i}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn heights_count_the_lines_layout_gives_a_json_document(
        text in json_text(true),
        width in prop_oneof![1usize..40, Just(80usize)],
        wrap in any::<bool>(),
        tokens in any::<bool>(),
        cut in (0usize..64, 0usize..64),
    ) {
        check(&text, Kind::Json, width, wrap, tokens, cut);
    }

    #[test]
    fn heights_count_the_lines_layout_gives_a_json_lines_document(
        text in json_lines_text(),
        width in prop_oneof![1usize..40, Just(80usize)],
        wrap in any::<bool>(),
        tokens in any::<bool>(),
        cut in (0usize..64, 0usize..64),
    ) {
        check(&text, Kind::JsonLines, width, wrap, tokens, cut);
    }
}
