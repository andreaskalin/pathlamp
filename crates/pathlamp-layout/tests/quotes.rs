//! Quotes and alerts: bars, labels, nesting, wrapping, mapping.

mod common;

use common::{doc, text, texts, width};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, layout};

fn at(md: &str, w: usize, glyphs: Glyphs) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), glyphs)
}

fn uni(md: &str, w: usize) -> Layout {
    at(md, w, Glyphs::Unicode)
}

#[test]
fn a_quote_line_is_prefixed_with_a_bar_per_glyph_set() {
    assert_eq!(texts(&uni("> hello\n", 40)), vec!["│ hello"]);
    assert_eq!(texts(&at("> hello\n", 40, Glyphs::Basic)), vec!["│ hello"]);
    assert_eq!(texts(&at("> hello\n", 40, Glyphs::Ascii)), vec!["| hello"]);
    let l = uni("> hello\n", 40);
    assert_eq!(l.lines[0].runs[0].class, "quote.bar");
    assert_eq!(l.lines[0].runs[0].text, "│ ");
    assert_eq!(l.lines[0].runs[1].class, "text");
}

#[test]
fn a_quote_nested_in_a_quote_stacks_the_bar_once_per_level() {
    assert_eq!(texts(&uni("> > deep\n", 40)), vec!["│ │ deep"]);
    assert_eq!(
        texts(&at("> a\n>\n> > b\n>\n> > > c\n", 40, Glyphs::Ascii)),
        vec!["| a", "| ", "| | b", "| ", "| | | c"]
    );
    let l = uni("> > deep\n", 40);
    let bars: Vec<&str> = l.lines[0]
        .runs
        .iter()
        .filter(|r| r.class == "quote.bar")
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(bars, vec!["│ ", "│ "]);
}

#[test]
fn wrapping_keeps_the_bar_on_every_continuation_line() {
    let l = uni("> aaa bbb ccc ddd eee\n", 10);
    assert_eq!(texts(&l), vec!["│ aaa bbb", "│ ccc ddd", "│ eee"]);
    for line in &l.lines {
        assert_eq!(line.runs[0].class, "quote.bar");
        assert!(width(line) <= 10);
    }
    let l = uni("> > aaa bbb ccc\n", 9);
    assert_eq!(texts(&l), vec!["│ │ aaa", "│ │ bbb", "│ │ ccc"]);
}

#[test]
fn a_break_keeps_the_bar() {
    assert_eq!(texts(&uni("> a  \n> b\n", 40)), vec!["│ a", "│ b"]);
}

#[test]
fn blank_lines_between_blocks_of_a_quote_keep_the_bar() {
    let l = uni("> a\n>\n> b\n", 40);
    assert_eq!(texts(&l), vec!["│ a", "│ ", "│ b"]);
    assert_eq!(l.lines[1].runs.len(), 1);
    assert_eq!(l.lines[1].runs[0].class, "quote.bar");
}

#[test]
fn a_quote_is_separated_from_its_neighbours_like_any_block() {
    assert_eq!(
        texts(&uni("a\n\n> b\n\nc\n", 40)),
        vec!["a", "", "│ b", "", "c"]
    );
}

#[test]
fn an_empty_quote_still_shows_its_bar() {
    let l = uni(">\n", 40);
    assert_eq!(texts(&l), vec!["│ "]);
}

#[test]
fn a_quote_holds_lists_headings_and_code_blocks_under_its_bar() {
    let l = uni("> # T\n>\n> - a\n> - b\n>\n> ```\n> x\n> ```\n", 40);
    let t = texts(&l);
    assert!(t.iter().all(|s| s.starts_with('│')), "{t:?}");
    assert!(t.contains(&"│ • a".to_string()), "{t:?}");
    assert!(t.iter().any(|s| s.contains("# T")), "{t:?}");
}

#[test]
fn a_list_inside_a_quote_wraps_under_its_bar_and_marker() {
    let l = uni("> - aaa bbb ccc ddd\n", 12);
    assert_eq!(texts(&l), vec!["│ • aaa bbb", "│   ccc ddd"]);
}

#[test]
fn a_quote_inside_a_list_item_sits_after_the_marker_and_wraps_under_it() {
    let l = uni("- > aaa bbb ccc ddd\n", 12);
    assert_eq!(texts(&l), vec!["• │ aaa bbb", "  │ ccc ddd"]);
    let l = uni("- a\n\n  > q1\n  >\n  > q2\n", 40);
    assert_eq!(texts(&l), vec!["• a", "", "  │ q1", "  │ ", "  │ q2"]);
    let l = uni("1. > x\n", 40);
    assert_eq!(texts(&l), vec!["1. │ x"]);
}

#[test]
fn a_quote_in_a_quote_in_a_list_in_a_quote_stacks_everything() {
    let l = uni("> - > xx yy zz\n", 12);
    assert_eq!(texts(&l), vec!["│ • │ xx yy", "│   │ zz"]);
}

#[test]
fn bars_map_to_no_source_and_text_keeps_its_offsets() {
    let md = "> ab cd\n";
    let l = uni(md, 40);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 0 }), None);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 1 }), None);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 2 }), Some(2));
    assert_eq!(l.map.to_cell(2), Some(Cell { line: 0, col: 2 }));
    assert_eq!(l.lines[0].block, "b1.1");
}

#[test]
fn an_alert_has_a_label_line_of_class_alert_kind_title_before_its_content() {
    let l = uni("> [!NOTE]\n> A note.\n", 40);
    assert_eq!(texts(&l), vec!["│ Note", "│ A note."]);
    assert_eq!(l.lines[0].runs[0].class, "alert.note");
    assert_eq!(l.lines[0].runs[0].text, "│ ");
    assert_eq!(l.lines[0].runs[1].class, "alert.note.title");
    assert_eq!(l.lines[0].runs[1].text, "Note");
    assert_eq!(l.lines[1].runs[0].class, "alert.note");
    assert_eq!(l.lines[1].runs[1].class, "text");
}

#[test]
fn every_alert_kind_has_its_label_and_classes() {
    for (src, label, kind) in [
        ("NOTE", "Note", "note"),
        ("tip", "Tip", "tip"),
        ("IMPORTANT", "Important", "important"),
        ("Warning", "Warning", "warning"),
        ("CAUTION", "Caution", "caution"),
    ] {
        let l = at(&format!("> [!{src}]\n> body\n"), 40, Glyphs::Ascii);
        assert_eq!(texts(&l), vec![format!("| {label}"), "| body".to_string()]);
        assert_eq!(l.lines[0].runs[0].class, format!("alert.{kind}"));
        assert_eq!(l.lines[0].runs[1].class, format!("alert.{kind}.title"));
        assert_eq!(l.lines[1].runs[0].class, format!("alert.{kind}"));
    }
}

#[test]
fn an_alert_without_content_is_just_its_label() {
    assert_eq!(texts(&uni("> [!WARNING]\n", 40)), vec!["│ Warning"]);
}

#[test]
fn an_alert_separates_its_blocks_with_a_blank_line_that_keeps_the_bar() {
    let l = uni("> [!TIP]\n> a\n>\n> b\n", 40);
    assert_eq!(texts(&l), vec!["│ Tip", "│ a", "│ ", "│ b"]);
    assert_eq!(l.lines[2].runs[0].class, "alert.tip");
}

#[test]
fn alert_wrapping_keeps_the_bar_and_the_label_wraps_at_narrow_widths() {
    let l = uni("> [!IMPORTANT]\n> aaa bbb ccc\n", 8);
    assert_eq!(
        texts(&l),
        vec!["│ Import", "│ ant", "│ aaa", "│ bbb", "│ ccc"]
    );
}

#[test]
fn the_label_maps_to_the_marker_text_in_the_source() {
    let md = "> [!NOTE]\n> A note.\n";
    let l = uni(md, 40);
    // `N` of `[!NOTE]` is at offset 4.
    assert_eq!(l.map.to_source(Cell { line: 0, col: 2 }), Some(4));
    assert_eq!(l.map.to_source(Cell { line: 0, col: 5 }), Some(7));
    assert_eq!(l.map.to_source(Cell { line: 0, col: 0 }), None);
    assert_eq!(l.map.to_cell(2), Some(Cell { line: 0, col: 2 }));
    assert_eq!(l.lines[0].block, "b1");
    assert_eq!(l.lines[0].source.start.offset, 0);
}

#[test]
fn a_quote_nests_inside_an_alert_and_the_other_way_round() {
    let l = uni("> [!NOTE]\n> > inner\n", 40);
    assert_eq!(texts(&l), vec!["│ Note", "│ │ inner"]);
    assert_eq!(l.lines[1].runs[0].class, "alert.note");
    assert_eq!(l.lines[1].runs[1].class, "quote.bar");
}

#[test]
fn quotes_and_alerts_lay_out_alone_as_in_a_document() {
    let d = doc("para\n\n> [!NOTE]\n> a\n\n> q\n");
    let whole = layout(&d, 40, &LayoutOptions::default(), Glyphs::Unicode);
    for i in [1, 2] {
        let alone =
            pathlamp_layout::layout_block(&d, i, 40, &LayoutOptions::default(), Glyphs::Unicode);
        assert!(!alone.lines.is_empty());
        assert!(alone.lines.iter().all(|l| whole.lines.contains(l)));
    }
}

#[test]
fn the_gfm_fixture_alerts_lay_out_at_many_widths() {
    let md = include_str!("../../../fixtures/markdown/gfm.md");
    for w in [1, 2, 5, 10, 20, 40, 80] {
        assert!(!uni(md, w).lines.is_empty());
    }
    let t = texts(&uni(md, 40));
    for label in [
        "│ Note",
        "│ Lower case",
        "│ Important",
        "│ Warning",
        "│ Caution",
    ] {
        assert!(t.contains(&label.to_string()), "{label} in {t:#?}");
    }
    assert!(t.contains(&"│ Tip body.".to_string()));
    let l = uni(md, 40);
    assert!(
        l.lines
            .iter()
            .flat_map(|l| &l.runs)
            .any(|r| r.class == "alert.caution.title")
    );
    let _ = text(&l.lines[0]);
}

#[test]
fn a_custom_title_replaces_the_kind_name_and_maps_to_its_source() {
    let md = "> [!tip] Lower case\n> Tip body.\n";
    let l = uni(md, 40);
    assert_eq!(texts(&l), vec!["│ Lower case", "│ Tip body."]);
    assert_eq!(l.lines[0].runs[0].class, "alert.tip");
    assert_eq!(l.lines[0].runs[1].class, "alert.tip.title");
    assert_eq!(l.lines[0].runs[1].text, "Lower case");
    let at = md.find("Lower").unwrap();
    assert_eq!(l.map.to_source(Cell { line: 0, col: 2 }), Some(at));
    assert_eq!(l.map.to_source(Cell { line: 0, col: 11 }), Some(at + 9));
    assert_eq!(l.map.to_cell(at + 6), Some(Cell { line: 0, col: 8 }));
}

#[test]
fn a_custom_title_wraps_with_the_bar_kept() {
    let l = uni("> [!NOTE] aaa bbb ccc\n> body\n", 9);
    assert_eq!(texts(&l), vec!["│ aaa bbb", "│ ccc", "│ body"]);
    assert!(
        l.lines[..2]
            .iter()
            .all(|line| line.runs[0].class == "alert.note")
    );
}
