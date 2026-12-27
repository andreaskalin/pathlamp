//! A byte order mark before a code block has no width: it takes nothing off
//! the lines of the block, and every cell is of the character it is of
//! without the mark.

mod common;

use common::{doc, lay, texts, width};
use pathlamp_layout::{Cell, CodeLine, code_line, code_lines};
use pathlamp_model::{Block, BlockKind};

const MARK: &str = "\u{feff}";

/// The rows of `md`, and where in it each cell of them is from.
fn rows(md: &str) -> (Vec<String>, Vec<Vec<Option<usize>>>) {
    let layout = lay(&doc(md));
    let of_row = |(line, row)| {
        (0..width(row))
            .map(|col| layout.map.to_source(Cell { line, col }))
            .collect()
    };
    let places = layout.lines.iter().enumerate().map(of_row).collect();
    (texts(&layout), places)
}

fn first_code(blocks: &[Block]) -> Option<&Block> {
    blocks.iter().find_map(|block| match block.kind {
        BlockKind::Code { .. } | BlockKind::Math { .. } => Some(block),
        _ => first_code(&block.children),
    })
}

/// The lines of the first code block of `md`, looked at together and each
/// alone.
fn code(md: &str) -> [Vec<&str>; 2] {
    let d = doc(md);
    let block = first_code(&d.blocks).unwrap();
    let together = code_lines(md, block).into_iter().map(|at| &md[at]);
    let lines = block.source.start.line..=d.text.line_count();
    let alone = lines.filter_map(|line| {
        let at = d.text.line_starts()[line - 1];
        let end = at + d.text.line_text(line)?.len();
        match code_line(md, block, at..end) {
            CodeLine::Code(at) if end <= block.source.end.offset => Some(&md[at]),
            _ => None,
        }
    });
    [together.collect(), alone.collect()]
}

/// The first code block of `md` has the lines `expected` with a byte order mark
/// before `md` and without, and is laid out alike.
#[track_caller]
fn assert_keeps(md: &str, expected: &[&str]) {
    let marked = format!("{MARK}{md}");
    assert_eq!(code(md), [expected, expected], "no mark: {md:?}");
    assert_eq!(code(&marked), [expected, expected], "{marked:?}");

    let (plain, mut places) = rows(md);
    let (shown, shown_places) = rows(&marked);
    assert_eq!(shown, plain, "{marked:?}");
    for place in places.iter_mut().flatten().flatten() {
        *place += MARK.len();
    }
    assert_eq!(shown_places, places, "{marked:?}");
}

#[test]
fn a_fence_keeps_the_indent_of_its_lines() {
    let lines = ["  a", " b", "\tc"];
    assert_keeps("```\n  a\n b\n\tc\n```\n", &lines);
    assert_keeps("~~~ python\r\n  a\r\n b\r\n\tc\r\n~~~\r\n", &lines);
    // Not closed, and indented itself.
    assert_keeps("```\n  a\n b\n\tc", &lines);
    assert_keeps("  ```\n    a\n   b\n  \tc\n  ```\n", &lines);
}

#[test]
fn an_indented_block_keeps_what_is_over_four_columns() {
    assert_keeps("    a\n      b\n     c\n", &["a", "  b", " c"]);
}

#[test]
fn a_math_fence_keeps_the_indent_of_its_lines() {
    assert_keeps("```math\n x\n  y\n```\n", &[" x", "  y"]);
}

#[test]
fn code_in_a_list_keeps_its_indent() {
    assert_keeps("- ```\n    a\n   b\n  ```\n", &["  a", " b"]);
    assert_keeps("-     a\n        b\n", &["a", "  b"]);
}

#[test]
fn guard_code_in_a_quote_keeps_its_indent() {
    assert_keeps("> ```\n>   a\n>  b\n> ```\n", &["  a", " b"]);
}

#[test]
fn guard_an_indent_of_a_tab_is_four_columns() {
    assert_keeps("\ta\n\t b\n\t\tc\n", &["a", " b", "\tc"]);
}

#[test]
fn guard_a_fence_further_down_keeps_its_indent() {
    assert_keeps("- x\n\n  ```\n    a\n  ```\n", &["  a"]);
    assert_keeps("x\n\n```\n  a\n```\n", &["  a"]);
}
