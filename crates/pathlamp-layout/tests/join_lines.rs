//! Soft breaks join as a space (`LayoutOptions::join_lines`, the
//! `view.join_lines` option); hard breaks still end the line.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, layout};

fn at(md: &str, w: usize) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), Glyphs::Unicode)
}

fn kept(md: &str, w: usize) -> Layout {
    let options = LayoutOptions {
        join_lines: false,
        ..LayoutOptions::default()
    };
    layout(&doc(md), w, &options, Glyphs::Unicode)
}

/// Four source lines of 20 columns each.
const FOUR: &str = "aaaa bbbb cccc dddd\n\
                    eeee ffff gggg hhhh\n\
                    iiii jjjj kkkk llll\n\
                    mmmm nnnn oooo pppp\n";

#[test]
fn joining_is_the_default() {
    assert!(LayoutOptions::default().join_lines);
}

#[test]
fn soft_broken_lines_join_into_one_line_at_a_wide_width() {
    let l = at(FOUR, 100);
    assert_eq!(
        texts(&l),
        vec!["aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp"]
    );
}

#[test]
fn soft_broken_lines_wrap_by_width_alone_at_a_narrow_width() {
    let l = at(FOUR, 30);
    assert_eq!(
        texts(&l),
        vec![
            "aaaa bbbb cccc dddd eeee ffff",
            "gggg hhhh iiii jjjj kkkk llll",
            "mmmm nnnn oooo pppp",
        ]
    );
}

#[test]
fn hard_breaks_still_end_the_line_at_any_width() {
    let md = "one  \ntwo\\\nthree\nfour";
    for w in [10, 30, 100] {
        assert_eq!(texts(&at(md, w)), vec!["one", "two", "three four"], "{w}");
    }
}

#[test]
fn join_lines_off_keeps_the_source_line_endings() {
    let l = kept(FOUR, 100);
    assert_eq!(
        texts(&l),
        vec![
            "aaaa bbbb cccc dddd",
            "eeee ffff gggg hhhh",
            "iiii jjjj kkkk llll",
            "mmmm nnnn oooo pppp",
        ]
    );
}

#[test]
fn the_joining_space_maps_to_the_line_ending() {
    for (md, ending) in [("ab\ncd", 2..3), ("ab\r\ncd", 2..4)] {
        let l = at(md, 80);
        assert_eq!(texts(&l), vec!["ab cd"]);
        let space = Cell { line: 0, col: 2 };
        assert_eq!(l.map.to_source(space), Some(ending.start), "{md:?}");
        assert_eq!(l.map.to_cell(ending.start), Some(space));
        let c = Cell { line: 0, col: 3 };
        assert_eq!(l.map.to_source(c), Some(ending.end), "{md:?}");
        assert_eq!(l.map.to_cell(ending.end), Some(c));
    }
}

#[test]
fn a_joined_line_spans_the_source_lines_it_covers() {
    let l = at("ab\ncd\nef", 80);
    assert_eq!(l.lines.len(), 1);
    assert_eq!(l.lines[0].source.start.line, 1);
    assert_eq!(l.lines[0].source.end.line, 3);
    let l = at("ab\ncd ef", 4);
    assert_eq!(texts(&l), vec!["ab", "cd", "ef"]);
    assert_eq!(l.lines[1].source.start.line, 2);
}

#[test]
fn a_link_after_a_joined_soft_break_keeps_its_id_and_cells() {
    let md = "see\n[the docs](x) now";
    let l = at(md, 80);
    assert_eq!(texts(&l), vec!["see the docs now"]);
    let link = l.lines[0]
        .runs
        .iter()
        .find(|r| r.link.is_some())
        .expect("a link run");
    assert_eq!(link.text, "the docs");
    assert_eq!(link.link.as_deref(), Some("l1"));
    let t = md.find("the").unwrap();
    assert_eq!(l.map.to_cell(t), Some(Cell { line: 0, col: 4 }));
}

#[test]
fn list_items_quotes_and_footnotes_join_too() {
    let l = at(
        "- one\n  two\n\n> three\n> four\n\nx[^n]\n\n[^n]: five\n    six\n",
        80,
    );
    let all = texts(&l);
    for joined in ["one two", "three four", "five six"] {
        assert!(
            all.iter().any(|t| t.contains(joined)),
            "{joined:?} not in {all:?}"
        );
    }
}

#[test]
fn a_heading_with_a_soft_break_joins_like_a_paragraph() {
    let l = at("Set *ext*\nmore\n---\n", 80);
    assert_eq!(texts(&l), vec!["## Set ext more"]);
}
