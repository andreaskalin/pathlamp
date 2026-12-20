//! Greedy wrapping of paragraphs at the layout width.

mod common;

use common::{doc, plain_text, text, texts, width};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, layout};

fn at(md: &str, w: usize) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), Glyphs::Unicode)
}

#[test]
fn words_wrap_greedily_and_the_space_at_the_wrap_is_dropped() {
    let l = at("aaa bbb ccc dd e", 7);
    assert_eq!(texts(&l), vec!["aaa bbb", "ccc dd", "e"]);
    assert!(l.lines.iter().all(|line| line.block == "b1"));
}

#[test]
fn a_word_that_fits_the_line_exactly_stays() {
    assert_eq!(texts(&at("abcd efgh", 4)), vec!["abcd", "efgh"]);
    assert_eq!(texts(&at("abcd efgh", 9)), vec!["abcd efgh"]);
}

#[test]
fn a_word_longer_than_the_width_is_broken_and_nothing_is_lost() {
    let l = at("ab extraordinarily cd", 5);
    assert_eq!(texts(&l), vec!["ab", "extra", "ordin", "arily", "cd"]);
    let joined: String = texts(&l).concat();
    assert_eq!(joined, "abextraordinarilycd");
}

#[test]
fn a_word_too_long_for_a_line_starts_a_line_of_its_own_and_breaks_there() {
    let l = at("ab extraordinarily", 8);
    assert_eq!(texts(&l), vec!["ab", "extraord", "inarily"]);
    // Leading space of a line is kept if the first word fits after it,
    // else dropped.
    assert_eq!(texts(&at("`  abc`", 8)), vec!["  abc"]);
    assert_eq!(
        texts(&at("`  extraordinarily`", 8)),
        vec!["extraord", "inarily"]
    );
}

#[test]
fn a_wide_grapheme_that_does_not_fit_moves_to_the_next_line() {
    let l = at("日本語日本語", 5);
    assert_eq!(texts(&l), vec!["日本", "語日", "本語"]);
    assert!(l.lines.iter().all(|line| width(line) <= 5));
}

#[test]
fn a_grapheme_cluster_is_never_split() {
    let family = "👨\u{200d}👩\u{200d}👧";
    let l = at(&format!("{family}{family}{family}"), 3);
    assert_eq!(texts(&l), vec![family, family, family]);
    let l = at("e\u{301}e\u{301}e\u{301}", 1);
    assert_eq!(texts(&l), vec!["e\u{301}"; 3]);
}

#[test]
fn width_one_gives_a_wide_grapheme_a_line_of_its_own_and_overflows() {
    let l = at("a日b", 1);
    assert_eq!(texts(&l), vec!["a", "日", "b"]);
    assert_eq!(width(&l.lines[1]), 2);
    assert_eq!(width(&l.lines[0]), 1);
}

#[test]
fn width_zero_is_like_width_one() {
    assert_eq!(texts(&at("ab c", 0)), vec!["a", "b", "c"]);
}

#[test]
fn hard_breaks_still_break_and_each_part_wraps() {
    let l = at("aaa bbb  \nccc ddd", 4);
    assert_eq!(texts(&l), vec!["aaa", "bbb", "ccc", "ddd"]);
}

#[test]
fn leading_space_of_a_continuation_line_is_dropped_whatever_its_length() {
    assert_eq!(texts(&at("aaaa      bbbb", 4)), vec!["aaaa", "bbbb"]);
}

#[test]
fn runs_keep_their_classes_across_a_wrap() {
    let l = at("aa **bb cc** dd", 5);
    assert_eq!(texts(&l), vec!["aa bb", "cc dd"]);
    let classes: Vec<Vec<(&str, &str)>> = l
        .lines
        .iter()
        .map(|line| {
            line.runs
                .iter()
                .map(|r| (r.text.as_str(), r.class.as_str()))
                .collect()
        })
        .collect();
    assert_eq!(
        classes,
        vec![
            vec![("aa ", "text"), ("bb", "strong")],
            vec![("cc", "strong"), (" dd", "text")],
        ]
    );
}

#[test]
fn a_tab_expands_by_its_column_in_the_unwrapped_line() {
    let l = at("a\tb", 80);
    assert_eq!(texts(&l), vec!["a   b"]);
    let l = at("abc\tdef", 5);
    assert_eq!(texts(&l), vec!["abc", "def"]);
}

#[test]
fn line_sources_are_contiguous_and_cover_the_paragraph() {
    let md = "aaa bbb ccc dd e\n";
    let d = doc(md);
    let l = layout(&d, 7, &LayoutOptions::default(), Glyphs::Unicode);
    let b = &d.blocks[0];
    assert_eq!(l.lines[0].source.start, b.source.start);
    assert_eq!(l.lines.last().unwrap().source.end, b.source.end);
    for pair in l.lines.windows(2) {
        assert_eq!(pair[0].source.end, pair[1].source.start);
    }
    let starts: Vec<usize> = l.lines.iter().map(|x| x.source.start.offset).collect();
    assert_eq!(starts, vec![0, 8, 15]);
}

#[test]
fn the_map_follows_the_wrap() {
    let md = "aaa bbb ccc";
    let l = at(md, 7);
    assert_eq!(
        l.map.to_cell(md.find("ccc").unwrap()),
        Some(Cell { line: 1, col: 0 })
    );
    assert_eq!(
        l.map.to_source(Cell { line: 1, col: 2 }),
        Some(md.find("ccc").unwrap() + 2)
    );
    // The space dropped at the wrap renders nothing: it maps to what follows.
    assert_eq!(l.map.to_cell(7), Some(Cell { line: 1, col: 0 }));
    assert_eq!(l.map.to_source(Cell { line: 0, col: 7 }), None);
}

fn corpus() -> Vec<&'static str> {
    vec![
        include_str!("../../../fixtures/text/cjk.txt"),
        include_str!("../../../fixtures/text/emoji.txt"),
        include_str!("../../../fixtures/text/combining-chars.txt"),
        include_str!("../../../fixtures/text/long-words.txt"),
        include_str!("../../../fixtures/markdown/inlines.md"),
        include_str!("../../../fixtures/markdown/prompt.md"),
        "a\tb   c\td e f",
        "a **b c** `d e` f\\\ng  \nh",
    ]
}

fn strip_space(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn paragraph_lines<'a>(l: &'a Layout, id: &str) -> impl Iterator<Item = &'a pathlamp_layout::Line> {
    let id = id.to_string();
    l.lines.iter().filter(move |line| line.block == id)
}

#[test]
fn wrapped_lines_join_to_the_paragraph_text_at_every_width() {
    for md in corpus() {
        let d = doc(md);
        for w in [1, 2, 3, 5, 20, 80] {
            let l = layout(&d, w, &LayoutOptions::default(), Glyphs::Unicode);
            for b in d
                .blocks
                .iter()
                .filter(|b| b.kind == pathlamp_model::BlockKind::Paragraph)
            {
                let got: String = paragraph_lines(&l, &b.id).map(text).collect();
                assert_eq!(
                    strip_space(&got),
                    strip_space(&plain_text(&b.spans)),
                    "width {w}, {}",
                    b.id
                );
            }
        }
    }
}

#[test]
fn no_line_exceeds_the_width_for_wide_characters() {
    for md in corpus() {
        let d = doc(md);
        for w in [2, 3, 5, 20, 80] {
            let l = layout(&d, w, &LayoutOptions::default(), Glyphs::Unicode);
            for b in d
                .blocks
                .iter()
                .filter(|b| b.kind == pathlamp_model::BlockKind::Paragraph)
            {
                for line in paragraph_lines(&l, &b.id) {
                    assert!(width(line) <= w, "width {w}: {:?}", text(line));
                }
            }
        }
    }
}

/// Adjacent strong spans are one style run, so the cluster U+1933 U+11D93
/// joins the space before it; at the start of a line it is a cell wider.
#[test]
fn no_line_exceeds_the_width_where_a_cluster_joined_the_space_before_it() {
    let md = "**a ****\u{1933}\u{11D93}e\u{301}****x y**";
    for (kind, prefix, lead) in [("paragraph", "", 0), ("list", "- ", 2), ("quote", "> ", 2)] {
        for w in lead + 2..lead + 12 {
            let l = at(&format!("{prefix}{md}"), w);
            for line in &l.lines {
                assert!(width(line) <= w, "{kind}, width {w}: {:?}", texts(&l));
            }
        }
    }
}

#[test]
fn headings_wrap_too_with_a_hanging_indent() {
    let l = at("# aaa bbb ccc", 7);
    assert_eq!(texts(&l), vec!["# aaa", "  bbb", "  ccc"]);
}

#[test]
fn the_ported_function_carries_the_markless_notice() {
    let src = include_str!("../src/wrap.rs");
    assert!(src.contains("Copyright (c) 2026 Josh V"));
    assert!(src.contains("MIT"));
    assert!(src.contains("wrap_spans"));
    let third = include_str!("../../../THIRD-PARTY.md");
    let ported = third.split("## Ported code").nth(1).expect("section");
    assert!(ported.contains("wrap_spans"));
    assert!(ported.contains("markless"));
    assert!(ported.contains("Josh V"));
}
