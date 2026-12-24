//! Lists: markers, hanging indents, tight and loose, tasks, nesting.

mod common;

use common::{doc, text, texts, width};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, layout};

fn at(md: &str, w: usize, glyphs: Glyphs) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), glyphs)
}

fn uni(md: &str, w: usize) -> Layout {
    at(md, w, Glyphs::Unicode)
}

/// Leading spaces of a line's text.
fn indent(s: &str) -> usize {
    s.len() - s.trim_start().len()
}

#[test]
fn ordered_list_aligns_every_continuation_line_past_the_two_digit_marker() {
    let md: String = (1..=10)
        .map(|n| format!("{n}. item number {n} is long enough to wrap around\n"))
        .collect();
    let l = uni(&md, 24);
    let t = texts(&l);
    // Numbers are right-aligned: every marker is three columns and a space.
    assert!(t.contains(&" 9. item number 9 is".to_string()), "{t:#?}");
    assert!(t.iter().any(|s| s.starts_with("10. item number 10")));
    let markers = l
        .lines
        .iter()
        .filter(|line| line.runs[0].class == "list.marker")
        .count();
    assert_eq!(markers, 10);
    for line in &l.lines {
        if line.runs[0].class == "list.marker" {
            assert_eq!(line.runs[0].text.len(), 4, "{:?}", text(line));
        } else {
            assert_eq!(line.runs[0].text, "    ", "{:?}", text(line));
            assert_eq!(line.runs[0].class, "prefix");
        }
        assert!(width(line) <= 24);
    }
}

#[test]
fn an_ordered_list_numbers_from_start() {
    let l = uni("7. a\n8. b\n9. c\n10. d\n", 40);
    assert_eq!(texts(&l), vec![" 7. a", " 8. b", " 9. c", "10. d"]);
    let l = uni("3. a\n4. b\n", 40);
    assert_eq!(texts(&l), vec!["3. a", "4. b"]);
}

#[test]
fn a_tight_list_has_no_blank_line_between_items_and_a_loose_one_has_one() {
    assert_eq!(
        texts(&uni("- a\n- b\n- c\n", 40)),
        vec!["• a", "• b", "• c"]
    );
    let l = uni("- a\n\n- b\n\n- c\n", 40);
    assert_eq!(texts(&l), vec!["• a", "", "• b", "", "• c"]);
}

#[test]
fn a_loose_item_separates_its_own_blocks_with_a_blank_line() {
    let l = uni("- a\n\n  b\n- c\n\n- d\n", 40);
    assert_eq!(
        texts(&l),
        vec!["• a", "", "  b", "", "• c", "", "• d"],
        "blank lines carry no trailing indent"
    );
}

#[test]
fn task_items_show_their_state() {
    let l = uni("- [ ] todo\n- [x] done\n- plain\n", 40);
    assert_eq!(texts(&l), vec!["• ☐ todo", "• ☑ done", "• plain"]);
    assert_eq!(l.lines[0].runs[1].class, "list.task.todo");
    assert_eq!(l.lines[1].runs[1].class, "list.task.done");
    let l = at("- [ ] todo\n- [x] done\n", 40, Glyphs::Ascii);
    assert_eq!(texts(&l), vec!["* [ ] todo", "* [x] done"]);
}

#[test]
fn a_wrapped_task_item_lines_up_under_its_text() {
    let l = uni("- [x] aaa bbb ccc ddd\n", 12);
    assert_eq!(texts(&l), vec!["• ☑ aaa bbb", "    ccc ddd"]);
}

#[test]
fn bullets_change_with_depth_and_glyph_set() {
    let md = "- a\n  - b\n    - c\n      - d\n";
    assert_eq!(
        texts(&uni(md, 40)),
        vec!["• a", "  ◦ b", "    ▪ c", "      • d"]
    );
    assert_eq!(
        texts(&at(md, 40, Glyphs::Basic)),
        vec!["* a", "  - b", "    + c", "      * d"]
    );
    assert_eq!(
        texts(&at(md, 40, Glyphs::Ascii)),
        vec!["* a", "  - b", "    + c", "      * d"]
    );
}

#[test]
fn nesting_indents_by_the_parents_marker_width_per_level() {
    let md = "1. one\n   - two\n     1. three\n        - four\n";
    let l = uni(md, 40);
    let t = texts(&l);
    assert_eq!(
        t,
        vec!["1. one", "   ◦ two", "     1. three", "        • four"]
    );
    // Leading column of each line grows with its depth.
    let cols: Vec<usize> = t.iter().map(|s| indent(s)).collect();
    assert_eq!(cols, vec![0, 3, 5, 8]);
}

#[test]
fn a_nested_list_wraps_under_its_own_marker_and_stacks_the_parents_indent() {
    let l = uni("- outer\n  - aaa bbb ccc ddd\n", 12);
    assert_eq!(texts(&l), vec!["• outer", "  ◦ aaa bbb", "    ccc ddd"]);
}

#[test]
fn a_list_inside_an_ordered_item_uses_a_marker_width_of_its_own() {
    let md = "9. a\n10. b\n    1. x\n    2. y\n";
    let l = uni(md, 40);
    assert_eq!(texts(&l), vec![" 9. a", "10. b", "    1. x", "    2. y"]);
}

#[test]
fn non_paragraph_children_are_laid_out_under_the_hanging_indent() {
    let l = uni("- a\n\n  ```\n  x\n  ```\n", 40);
    let t = texts(&l);
    assert_eq!(t[0], "• a");
    assert!(t[2..].iter().all(|s| s.starts_with("  ")), "{t:?}");
    assert!(t.iter().any(|s| s.trim_start().starts_with("│ x")), "{t:?}");
}

#[test]
fn a_first_child_that_is_a_list_shares_the_line_with_both_markers() {
    let l = uni("- - a\n  - b\n", 40);
    assert_eq!(texts(&l), vec!["• ◦ a", "  ◦ b"]);
}

#[test]
fn an_empty_item_still_shows_its_marker() {
    let l = uni("- a\n-\n- c\n", 40);
    assert_eq!(
        texts(&l).iter().map(|s| s.trim_end()).collect::<Vec<_>>(),
        vec!["• a", "•", "• c"]
    );
}

#[test]
fn markers_and_indents_map_to_no_source_and_text_keeps_its_offsets() {
    let md = "- ab cd\n  - ef\n";
    let l = uni(md, 40);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 0 }), None);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 2 }), Some(2));
    assert_eq!(l.map.to_source(Cell { line: 1, col: 0 }), None);
    assert_eq!(l.map.to_source(Cell { line: 1, col: 3 }), None);
    assert_eq!(
        l.map.to_source(Cell { line: 1, col: 4 }),
        Some(md.find("ef").unwrap())
    );
    assert_eq!(l.lines[1].block, "b1.1.2.1.1");
}

#[test]
fn a_list_lays_out_alone_as_it_does_in_a_document() {
    let d = doc("para\n\n- a\n- b\n");
    let whole = layout(&d, 40, &LayoutOptions::default(), Glyphs::Unicode);
    let alone =
        pathlamp_layout::layout_block(&d, 1, 40, &LayoutOptions::default(), Glyphs::Unicode);
    // The blank line above the list belongs to it.
    assert_eq!(texts(&alone), vec!["", "• a", "• b"]);
    assert_eq!(alone.lines, whole.lines[1..].to_vec());
}

#[test]
fn the_nested_lists_fixture_lays_out_at_many_widths() {
    let md = include_str!("../../../fixtures/markdown/nested-lists.md");
    for w in [1, 2, 5, 10, 20, 40, 80] {
        let l = uni(md, w);
        assert!(!l.lines.is_empty());
    }
    let t = texts(&uni(md, 40));
    assert!(t.iter().any(|s| s.contains("Level 7, the deepest")));
    assert!(t.iter().any(|s| s.contains("☐ Open task")));
    assert!(t.iter().any(|s| s.contains("☑ Done task")));
}

#[test]
fn a_table_that_is_a_task_item_s_first_block_starts_at_one_column() {
    let l = uni("- [ ] \n  | a | b |\n  |---|---|\n  | c | d |\n", 40);
    assert_eq!(texts(&l), vec!["• ☐  a │ b ", "    ───┼───", "     c │ d "]);
}

#[test]
fn a_quote_that_is_a_task_item_s_first_block_starts_at_one_column() {
    let l = uni("1. [x]\n   > aaa bbb ccc\n   > ddd\n", 14);
    assert_eq!(texts(&l), vec!["1. ☑ │ aaa bbb", "     │ ccc ddd"]);
}

#[test]
fn a_task_item_that_starts_with_any_other_block_has_its_checkbox() {
    for (md, first) in [
        ("- [ ]\n  # head\n", "• ☐ # head"),
        ("- [x]\n  - inner\n", "• ☑ ◦ inner"),
        ("- [ ]\n\n  ***\n", "• ☐ ───"),
        ("- [ ] \n", "• ☐"),
    ] {
        let l = uni(md, 30);
        assert!(texts(&l)[0].starts_with(first), "{md:?}: {:?}", texts(&l));
    }
}
