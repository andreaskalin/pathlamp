//! Numbered code blocks: with `LayoutOptions::code_line_numbers` a
//! framed code block has a gutter inside its frame, outside the text:
//! `│ ` + the number right-aligned + ` ` + the code + ` │`.

mod common;

use codeless_layout::{
    BlockMode, Cell, CodeLayout, Glyphs, Layout, LayoutOptions, layout, layout_blocks,
};
use common::{doc, text, texts, width};
use proptest::prelude::*;

fn numbered() -> LayoutOptions {
    LayoutOptions {
        code_line_numbers: true,
        ..LayoutOptions::default()
    }
}

fn lay_with(md: &str, w: usize, o: &LayoutOptions) -> Layout {
    layout(&doc(md), w, o, Glyphs::Unicode)
}

fn lay_at(md: &str, w: usize) -> Layout {
    lay_with(md, w, &numbered())
}

/// `n` code lines `l1` .. `ln`, fenced.
fn fenced(n: usize) -> String {
    let body: String = (1..=n).map(|i| format!("l{i}\n")).collect();
    format!("```\n{body}```")
}

/// A numbered body row at frame width `w`: the number (empty for a
/// continuation) right-aligned in `digits`, then the code padded.
fn row(number: &str, digits: usize, content: &str, w: usize) -> String {
    let room = w - 4 - digits - 1;
    format!("│ {number:>digits$} {content:<room$} │")
}

#[test]
fn a_numbered_block_has_its_line_numbers_inside_the_frame() {
    let l = lay_at("```\nab\ncd\n```", 12);
    assert_eq!(
        texts(&l),
        vec![
            "┌──────────┐".to_string(),
            row("1", 1, "ab", 12),
            row("2", 1, "cd", 12),
            "└──────────┘".to_string(),
        ]
    );
}

#[test]
fn nine_lines_have_a_one_digit_gutter() {
    let l = lay_at(&fenced(9), 20);
    let t = texts(&l);
    assert_eq!(t.len(), 11);
    for (n, shown) in t.iter().enumerate().skip(1).take(9) {
        assert_eq!(shown, &row(&n.to_string(), 1, &format!("l{n}"), 20));
    }
}

#[test]
fn a_hundred_and_twenty_lines_have_a_three_digit_gutter() {
    let l = lay_at(&fenced(120), 20);
    let t = texts(&l);
    assert_eq!(t.len(), 122);
    assert_eq!(t[1], row("1", 3, "l1", 20));
    assert_eq!(t[9], row("9", 3, "l9", 20));
    assert_eq!(t[10], row("10", 3, "l10", 20));
    assert_eq!(t[120], row("120", 3, "l120", 20));
}

#[test]
fn ten_lines_need_two_digits() {
    let l = lay_at(&fenced(10), 20);
    assert_eq!(texts(&l)[1], row("1", 2, "l1", 20));
    assert_eq!(texts(&l)[10], row("10", 2, "l10", 20));
}

#[test]
fn prose_around_a_numbered_block_has_no_gutter() {
    let l = lay_at("before\n\n```\nab\n```\n\nafter", 12);
    let t = texts(&l);
    assert_eq!(t.first().unwrap(), "before");
    assert_eq!(t.last().unwrap(), "after");
    assert!(t.contains(&row("1", 1, "ab", 12)));
}

#[test]
fn an_indented_block_is_numbered_too() {
    let l = lay_at("    a\n    b\n", 10);
    assert_eq!(texts(&l)[1], row("1", 1, "a", 10));
    assert_eq!(texts(&l)[2], row("2", 1, "b", 10));
}

#[test]
fn a_blank_code_line_is_numbered() {
    let l = lay_at("```\na\n\nb\n```", 8);
    assert_eq!(texts(&l)[2], row("2", 1, "", 8));
    assert_eq!(texts(&l)[3], row("3", 1, "b", 8));
}

#[test]
fn a_wrapped_code_line_is_numbered_on_its_first_row_only() {
    let l = lay_at("```\nabcdefghijklmn\nxy\n```", 12);
    assert_eq!(
        texts(&l),
        vec![
            "┌──────────┐".to_string(),
            row("1", 1, "abcdef", 12),
            row("", 1, "ghijkl", 12),
            row("", 1, "mn", 12),
            row("2", 1, "xy", 12),
            "└──────────┘".to_string(),
        ]
    );
}

#[test]
fn the_frame_keeps_its_width_at_every_width() {
    let md = "```rust\nlet answer = 42; // a fairly long comment line\nx\n```";
    for w in [12, 30, 57, 80] {
        let l = lay_at(md, w);
        assert!(l.lines.len() >= 3);
        for line in &l.lines {
            assert_eq!(width(line), w, "{:?} at {w}", text(line));
        }
    }
}

#[test]
fn the_borders_are_those_of_the_unnumbered_frame() {
    let md = "```rust\nab\ncd\n```";
    let plain = lay_with(md, 14, &LayoutOptions::default());
    let l = lay_at(md, 14);
    assert_eq!(l.lines.len(), plain.lines.len());
    assert_eq!(l.lines[0], plain.lines[0]);
    assert_eq!(l.lines[3], plain.lines[3]);
}

#[test]
fn the_ascii_glyph_set_numbers_inside_plus_minus_and_bar() {
    let l = layout(&doc("```\nab\n```"), 12, &numbered(), Glyphs::Ascii);
    assert_eq!(
        texts(&l),
        vec![
            "+----------+".to_string(),
            "| 1 ab     |".to_string(),
            "+----------+".to_string(),
        ]
    );
}

#[test]
fn the_gutter_is_a_run_of_class_rule_and_the_code_is_not() {
    let l = lay_at("```\nab\n```\n", 12);
    let body = &l.lines[1];
    let rule: String = body
        .runs
        .iter()
        .filter(|r| r.class == "rule")
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(rule.trim(), "1", "{:?}", body.runs);
    assert!(
        body.runs
            .iter()
            .filter(|r| r.class != "rule")
            .all(|r| !r.text.contains('1')),
        "{:?}",
        body.runs
    );
}

#[test]
fn it_is_off_by_default_and_then_nothing_changes() {
    assert!(!LayoutOptions::default().code_line_numbers);
    let l = lay_with("```\nab\n```", 10, &LayoutOptions::default());
    assert_eq!(texts(&l)[1], "│ ab     │");
    assert!(l.code_blocks.is_empty());
}

#[test]
fn a_numbered_block_is_listed_with_its_frozen_width() {
    let l = lay_at(&fenced(9), 20);
    assert_eq!(
        l.code_blocks,
        vec![CodeLayout {
            block: "b1".to_string(),
            frozen_width: 4,
        }]
    );
    // `│ ` + 1 digit + the space after it.
    let l = lay_at(&fenced(120), 20);
    assert_eq!(l.code_blocks[0].frozen_width, 2 + 3 + 1);
}

#[test]
fn every_numbered_block_is_listed_in_document_order() {
    let md = format!("{}\n\ntext\n\n{}", fenced(9), fenced(10));
    let l = lay_at(&md, 20);
    assert_eq!(
        l.code_blocks,
        vec![
            CodeLayout {
                block: "b1".to_string(),
                frozen_width: 4,
            },
            CodeLayout {
                block: "b3".to_string(),
                frozen_width: 5,
            },
        ]
    );
}

#[test]
fn a_block_inside_a_list_is_listed_by_its_own_id() {
    let l = lay_at("- item\n\n  ```\n  ab\n  ```\n", 20);
    assert_eq!(l.code_blocks.len(), 1, "{:?}", texts(&l));
    assert!(l.code_blocks[0].block.starts_with("b1."));
}

#[test]
fn a_frame_that_cannot_fit_has_no_gutter_and_no_entry() {
    for w in 0..6 {
        let l = lay_at("```rust\nabcdefgh\n```", w);
        assert_eq!(
            l,
            lay_with("```rust\nabcdefgh\n```", w, &Default::default())
        );
        assert!(l.code_blocks.is_empty(), "width {w}");
    }
}

#[test]
fn a_scrolled_numbered_block_keeps_long_lines_whole_after_the_gutter() {
    let line = "let very_long_line = compute(argument_one, argument_two, argument_three);";
    let mut o = numbered();
    o.block_modes.insert("b1".to_string(), BlockMode::Scroll);
    let l = lay_with(&format!("```\n{line}\n```"), 30, &o);
    assert_eq!(l.lines.len(), 3);
    assert!(
        text(&l.lines[1]).starts_with("│ 1 let very_long_line"),
        "{}",
        text(&l.lines[1])
    );
    assert!(text(&l.lines[1]).contains(line));
    assert_eq!(l.code_blocks.len(), 1);
    assert_eq!(l.code_blocks[0].frozen_width, 4);
}

#[test]
fn a_scrolled_numbered_frame_is_as_wide_as_its_rows() {
    let line = "let very_long_line = compute(argument_one, argument_two, argument_three);";
    let mut o = numbered();
    o.block_modes.insert("b1".to_string(), BlockMode::Scroll);
    let l = lay_with(&format!("```\n{line}\n```"), 30, &o);
    let widths: Vec<usize> = l.lines.iter().map(width).collect();
    assert_eq!(widths, vec![line.len() + 6; 3]);
}

#[test]
fn a_short_scrolled_block_grows_its_frame_to_fit_the_gutter() {
    let md = format!("```\n{}```", "a\n".repeat(10));
    let mut o = numbered();
    o.block_modes.insert("b1".to_string(), BlockMode::Scroll);
    let t = texts(&lay_with(&md, 6, &o));
    assert_eq!(t[0], "┌───────┐");
    assert_eq!(t[1], row("1", 2, "a", 9));
    assert_eq!(t[10], row("10", 2, "a", 9));
}

#[test]
fn a_gutter_that_does_not_fit_is_not_drawn_and_freezes_nothing() {
    let l = lay_at(&fenced(10), 7);
    assert_eq!(text(&l.lines[1]), "│ l1  │");
    assert_eq!(
        l.code_blocks,
        vec![CodeLayout {
            block: "b1".to_string(),
            frozen_width: 0,
        }]
    );
}

fn at(l: &Layout, line: usize, col: usize) -> Option<usize> {
    l.map.to_source(Cell { line, col })
}

#[test]
fn gutter_cells_map_to_no_source_offset() {
    let md = "```rust\nab\ncd\n```";
    let l = lay_at(md, 14);
    let frozen = l.code_blocks[0].frozen_width;
    assert_eq!(frozen, 4);
    for line in [1, 2] {
        for col in 0..frozen {
            assert_eq!(at(&l, line, col), None, "line {line} col {col}");
        }
    }
    assert_eq!(at(&l, 1, frozen), Some(md.find("ab").unwrap()));
    assert_eq!(at(&l, 1, frozen + 1), Some(md.find('b').unwrap()));
    assert_eq!(at(&l, 2, frozen), Some(md.find("cd").unwrap()));
}

#[test]
fn every_source_offset_of_the_code_maps_after_the_gutter() {
    let md = fenced(12);
    let l = lay_at(&md, 20);
    let frozen = l.code_blocks[0].frozen_width;
    let mut offset = "```\n".len();
    for n in 1..=12 {
        let code = format!("l{n}");
        for i in 0..code.len() {
            let cell = l.map.to_cell(offset + i).expect("code maps to a cell");
            assert_eq!(cell.line, n, "offset {}", offset + i);
            assert!(cell.col >= frozen, "{cell:?} is inside the gutter");
        }
        offset += code.len() + 1;
    }
}

#[test]
fn a_wrapped_continuation_row_maps_after_the_gutter_too() {
    let md = "```\nabcdefghijklmn\n```";
    let l = lay_at(md, 12);
    let frozen = l.code_blocks[0].frozen_width;
    for col in 0..frozen {
        assert_eq!(at(&l, 2, col), None);
    }
    assert_eq!(at(&l, 2, frozen), Some(md.find('g').unwrap()));
    assert_eq!(
        l.map.to_cell(md.find('g').unwrap()),
        Some(Cell {
            line: 2,
            col: frozen
        })
    );
}

fn code_lines() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec("[a-z ]{0,30}", 0..15)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Numbered code lays out validly: the gutter maps to nothing, the
    /// frame keeps its width, a partial layout agrees with the full one
    /// and reuse keeps the code blocks.
    #[test]
    fn numbered_code_lays_out_validly(
        first in code_lines(),
        second in code_lines(),
        w in prop::sample::select(vec![0usize, 5, 6, 7, 10, 20, 40, 80]),
        scroll in any::<bool>(),
        mask in prop::collection::vec(any::<bool>(), 1..3),
    ) {
        let md = format!(
            "```\n{}\n```\n\npara\n\n```\n{}\n```\n",
            first.join("\n"),
            second.join("\n")
        );
        let d = doc(&md);
        let mut o = numbered();
        if scroll {
            o.block_modes.insert("b1".to_string(), BlockMode::Scroll);
        }
        let l = layout(&d, w, &o, Glyphs::Unicode);
        prop_assert_eq!(&layout(&d, w, &o, Glyphs::Unicode), &l, "deterministic");
        for CodeLayout { block, frozen_width } in &l.code_blocks {
            // The blank line above a block belongs to it; the frame
            // starts after it.
            let own: Vec<usize> = (0..l.lines.len())
                .filter(|i| &l.lines[*i].block == block && !l.lines[*i].runs.is_empty())
                .collect();
            prop_assert!(own.len() >= 2);
            for &i in &own[1..own.len() - 1] {
                prop_assert!(width(&l.lines[i]) >= *frozen_width);
                for col in 0..*frozen_width {
                    prop_assert_eq!(l.map.to_source(Cell { line: i, col }), None);
                }
            }
        }
        prop_assert_eq!(l.code_blocks.len(), if w >= 6 { 2 } else { 0 });
        if !scroll && w >= 6 {
            for line in l
                .lines
                .iter()
                .filter(|x| (x.block == "b1" || x.block == "b3") && !x.runs.is_empty())
            {
                prop_assert_eq!(width(line), w);
            }
        }
        let keep: Vec<String> = d
            .blocks
            .iter()
            .zip(mask.iter().cycle())
            .filter(|(_, k)| **k)
            .map(|(b, _)| b.id.clone())
            .collect();
        let part = layout_blocks(&d, w, &o, Glyphs::Unicode, None, &keep);
        let expected: Vec<&CodeLayout> = l
            .code_blocks
            .iter()
            .filter(|c| keep.iter().any(|k| c.block.split('.').next() == Some(k)))
            .collect();
        prop_assert_eq!(part.code_blocks.iter().collect::<Vec<_>>(), expected);
        let reused = layout_blocks(&d, w, &o, Glyphs::Unicode, Some(&l), &[]);
        prop_assert_eq!(&reused.code_blocks, &l.code_blocks);
    }
}
