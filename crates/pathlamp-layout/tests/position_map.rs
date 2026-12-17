//! Position map examples: both directions, including text that differs
//! from its source.

mod common;

use common::{doc, lay};
use pathlamp_layout::{Cell, Glyphs, LayoutOptions, layout};

fn cell(line: usize, col: usize) -> Cell {
    Cell { line, col }
}

#[test]
fn plain_text_maps_both_ways_one_cell_per_byte() {
    let l = lay(&doc("ab\ncd"));
    assert_eq!(l.map.to_cell(0), Some(cell(0, 0)));
    assert_eq!(l.map.to_cell(1), Some(cell(0, 1)));
    // The soft break joins as a space: the line ending is its cell.
    assert_eq!(l.map.to_cell(2), Some(cell(0, 2)));
    assert_eq!(l.map.to_cell(3), Some(cell(0, 3)));
    assert_eq!(l.map.to_source(cell(0, 4)), Some(4));
}

#[test]
fn a_wide_grapheme_covers_two_cells_mapping_to_its_start() {
    // "世" and "界" are three bytes and two columns each.
    let l = lay(&doc("世界x"));
    assert_eq!(l.map.to_source(cell(0, 0)), Some(0));
    assert_eq!(l.map.to_source(cell(0, 1)), Some(0));
    assert_eq!(l.map.to_source(cell(0, 2)), Some(3));
    assert_eq!(l.map.to_source(cell(0, 3)), Some(3));
    assert_eq!(l.map.to_source(cell(0, 4)), Some(6));
    assert_eq!(l.map.to_cell(3), Some(cell(0, 2)));
    // An offset inside a grapheme maps to the grapheme's first cell.
    assert_eq!(l.map.to_cell(4), Some(cell(0, 2)));
}

#[test]
fn a_sanitised_replacement_maps_all_its_cells_to_the_control_character() {
    // ESC at offset 1 renders as `^[`, two cells.
    let l = lay(&doc("a\x1b[b"));
    assert_eq!(l.map.to_source(cell(0, 1)), Some(1));
    assert_eq!(l.map.to_source(cell(0, 2)), Some(1));
    assert_eq!(l.map.to_source(cell(0, 3)), Some(2));
    assert_eq!(l.map.to_cell(1), Some(cell(0, 1)));
    assert_eq!(l.map.to_cell(2), Some(cell(0, 3)));
}

#[test]
fn an_expanded_tab_maps_all_its_cells_to_the_tab() {
    let l = layout(&doc("a\tb"), 80, &LayoutOptions::default(), Glyphs::Unicode);
    for col in 1..4 {
        assert_eq!(l.map.to_source(cell(0, col)), Some(1));
    }
    assert_eq!(l.map.to_source(cell(0, 4)), Some(2));
    assert_eq!(l.map.to_cell(2), Some(cell(0, 4)));
}

#[test]
fn a_backslash_escape_maps_the_backslash_to_the_escaped_character() {
    let l = lay(&doc("\\*x"));
    assert_eq!(common::texts(&l), vec!["*x"]);
    assert_eq!(l.map.to_source(cell(0, 0)), Some(1));
    assert_eq!(l.map.to_cell(0), Some(cell(0, 0)));
    assert_eq!(l.map.to_cell(1), Some(cell(0, 0)));
    assert_eq!(l.map.to_cell(2), Some(cell(0, 1)));
}

#[test]
fn an_entity_maps_as_one_unit_to_its_ampersand() {
    let md = "a &copy; b";
    let l = lay(&doc(md));
    assert_eq!(common::texts(&l), vec!["a © b"]);
    assert_eq!(l.map.to_source(cell(0, 2)), Some(2));
    assert_eq!(l.map.to_cell(5), Some(cell(0, 2)));
    assert_eq!(l.map.to_cell(md.find('b').unwrap()), Some(cell(0, 4)));
}

#[test]
fn a_literal_ampersand_entity_keeps_following_text_aligned() {
    let md = "&amp;a";
    let l = lay(&doc(md));
    assert_eq!(common::texts(&l), vec!["&a"]);
    assert_eq!(l.map.to_source(cell(0, 1)), Some(5));
}

#[test]
fn delimiters_map_to_the_following_rendered_text_and_are_never_hit() {
    let md = "a **b** c";
    let l = lay(&doc(md));
    assert_eq!(common::texts(&l), vec!["a b c"]);
    assert_eq!(l.map.to_cell(2), Some(cell(0, 2)));
    assert_eq!(l.map.to_cell(3), Some(cell(0, 2)));
    assert_eq!(l.map.to_cell(4), Some(cell(0, 2)));
    // The closing `**` precede " c".
    assert_eq!(l.map.to_cell(5), Some(cell(0, 3)));
    let hits: Vec<_> = (0..5).map(|c| l.map.to_source(cell(0, c))).collect();
    assert_eq!(hits, vec![Some(0), Some(1), Some(4), Some(7), Some(8)]);
}

#[test]
fn a_break_maps_to_the_start_of_the_next_line() {
    let l = lay(&doc("ab  \ncd"));
    assert_eq!(l.map.to_cell(2), Some(cell(1, 0)));
    assert_eq!(l.map.to_cell(4), Some(cell(1, 0)));
}

#[test]
fn an_offset_after_all_text_maps_to_the_end_of_the_last_line() {
    let l = lay(&doc("ab\n\n"));
    assert_eq!(l.map.to_cell(3), Some(cell(0, 2)));
}

#[test]
fn a_code_span_maps_its_content_past_backticks_and_stripped_spaces() {
    let md = "x `` a ` b `` y";
    let l = lay(&doc(md));
    assert_eq!(common::texts(&l), vec!["x a ` b y"]);
    assert_eq!(l.map.to_source(cell(0, 2)), Some(md.find('a').unwrap()));
    assert_eq!(l.map.to_source(cell(0, 4)), Some(md.find("` b").unwrap()));
    assert_eq!(l.map.to_source(cell(0, 6)), Some(md.find('b').unwrap()));
    assert_eq!(l.map.to_source(cell(0, 8)), Some(md.find('y').unwrap()));
}

#[test]
fn a_cell_past_the_end_of_a_line_maps_to_nothing() {
    let l = lay(&doc("ab"));
    assert_eq!(l.map.to_source(cell(0, 2)), None);
    assert_eq!(l.map.to_source(cell(1, 0)), None);
}

#[test]
fn text_after_an_earlier_block_maps_into_the_later_block() {
    let md = "one\n\ntwo";
    let l = lay(&doc(md));
    assert_eq!(l.map.to_cell(5), Some(cell(2, 0)));
    // The blank line between the blocks renders nothing: it maps to the
    // following text.
    assert_eq!(l.map.to_cell(4), Some(cell(2, 0)));
}

#[test]
fn a_grapheme_split_by_markup_is_measured_as_one() {
    // The spacing mark U+0B47 after `世` joins the wide `世` in one
    // grapheme of two cells, although alone it is one cell wide, when both
    // are in one style run.
    let md = "*世\u{b47}*x";
    let l = lay(&doc(md));
    assert_eq!(common::texts(&l), vec!["世\u{b47}x"]);
    assert_eq!(l.map.to_source(cell(0, 1)), Some(1));
    assert_eq!(l.map.to_source(cell(0, 2)), Some(md.find('x').unwrap()));
}

#[test]
fn a_grapheme_split_by_markup_is_measured_as_the_runs_are_drawn() {
    // Every style run is drawn on its own, so the mark after `*世*` does
    // not join the `世` of the run before it: it has a cell of its own.
    let md = "*世*\u{b47}x";
    let l = lay(&doc(md));
    assert_eq!(common::texts(&l), vec!["世\u{b47}x"]);
    assert_eq!(
        l.map.to_source(cell(0, 2)),
        Some(md.find('\u{b47}').unwrap())
    );
    assert_eq!(l.map.to_source(cell(0, 3)), Some(md.find('x').unwrap()));
}

/// At `width` columns, every cell of a paragraph maps into the source, and
/// back to the same offset; every offset maps to a cell.
fn assert_maps_everywhere(md: &str, width: usize) {
    let d = doc(md);
    let l = layout(&d, width, &LayoutOptions::default(), Glyphs::Unicode);
    for (i, line) in l.lines.iter().enumerate() {
        for col in 0..common::width(line) {
            let at = cell(i, col);
            let o = l
                .map
                .to_source(at)
                .unwrap_or_else(|| panic!("{md:?} at width {width}: cell {at:?} maps nowhere"));
            assert!(o <= md.len(), "cell {at:?} -> {o} outside the source");
            let back = l.map.to_cell(o).expect("a mapped offset maps back");
            assert_eq!(l.map.to_source(back), Some(o), "cell {at:?} -> {o}");
        }
    }
    for o in (0..=md.len()).filter(|&o| md.is_char_boundary(o)) {
        assert!(
            l.map.to_cell(o).is_some(),
            "{md:?}: offset {o} maps nowhere"
        );
    }
}

#[test]
fn a_spacing_mark_wrapped_to_its_own_line_maps_to_its_source() {
    // At one column the mark U+11937 in the emphasis cannot join the
    // previous line; wherever it lands, its cell maps into the source.
    let md = "_\u{d46}*\u{11937}*";
    assert_maps_everywhere(md, 1);
    let l = layout(&doc(md), 1, &LayoutOptions::default(), Glyphs::Unicode);
    let mark = l.map.to_cell(5).expect("the mark has a cell");
    let o = l.map.to_source(mark).expect("the mark's cell maps back");
    assert!((4..=10).contains(&o), "mark cell {mark:?} -> {o}");
}

/// At `width` columns, a cell on line `i` maps to an offset whose first cell
/// is on the same line, at or before it, with every cell in between showing
/// the same offset.
fn assert_first_cell_on_the_same_line(md: &str, width: usize) {
    let d = doc(md);
    let l = layout(&d, width, &LayoutOptions::default(), Glyphs::Unicode);
    for (i, line) in l.lines.iter().enumerate() {
        for col in 0..common::width(line) {
            let at = cell(i, col);
            let Some(o) = l.map.to_source(at) else {
                continue;
            };
            let first = l.map.to_cell(o).expect("a mapped offset maps back");
            assert!(
                first.line == i && first.col <= col,
                "{md:?} at width {width}: cell {at:?} -> offset {o}, \
                 whose first cell is {first:?} (line {i})"
            );
            for c in first.col..=col {
                assert_eq!(
                    l.map.to_source(cell(i, c)),
                    Some(o),
                    "{md:?} at width {width}: cell {at:?} -> {o}, first {first:?}, \
                     but cell {c} differs"
                );
            }
        }
    }
}

#[test]
fn a_control_character_after_a_tab_in_a_nested_list_has_its_first_cell_on_its_line() {
    // Not `assert_maps_everywhere`: that is for a paragraph, and the
    // cells of a list marker map to no source by design (`lists.rs`).
    assert_first_cell_on_the_same_line(" * * é\n\t\u{1b}*", 1);
}

#[test]
fn a_two_character_line_after_a_tab_in_a_nested_list_has_its_first_cell_on_its_line() {
    for w in [1, 2, 3] {
        assert_first_cell_on_the_same_line(" * * é\n\tz*", w);
    }
}

#[test]
fn a_bell_after_a_tab_in_a_nested_list_has_its_first_cell_on_its_line() {
    assert_first_cell_on_the_same_line(" * * é\n\t\u{7}*", 1);
}

#[test]
fn an_ascii_first_line_before_a_tab_indent_has_its_first_cell_on_its_line() {
    assert_first_cell_on_the_same_line(" * * e\n\t\u{1b}*", 1);
}

#[test]
fn a_trailing_newline_does_not_change_the_tab_indent_mapping() {
    assert_first_cell_on_the_same_line(" * * é\n\t\u{1b}*\n", 1);
}

#[test]
fn a_line_of_plain_text_is_stored_as_one_unit() {
    let l = layout(
        &doc("abc def"),
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    assert_eq!(l.map.unit_count(), 1);
}

#[test]
fn a_tab_splits_a_linear_stretch_into_three_units() {
    let l = layout(
        &doc("ab\tcd"),
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    assert_eq!(l.map.unit_count(), 3);
}
