//! An entity in an image's alt text, an entity shown as two graphemes, a
//! lone CR or a NUL in a code span, two spaces at the start of a code
//! span, and a link in an image's alt text: every cell maps to its own
//! source, and what follows is not lost.

mod common;

use common::{cells, doc, lay};
use pathlamp_layout::Cell;
use std::ops::Range;

/// Lay `md` out on one line and check that line grapheme by grapheme
/// against `want`: each grapheme shown with the range of `md` it came
/// from. Graphemes with the same range are the parts of one entity.
/// Every cell maps to the start of its grapheme's source, and every
/// offset of that source to the first cell shown from it. Of an image,
/// which `md` then starts with, the `[image: ` and `]` round the alt text
/// have no source and are not in `want`.
fn maps_at(md: &str, want: &[(&str, Range<usize>)]) {
    let l = lay(&doc(md));
    assert_eq!(l.lines.len(), 1, "{md:?} is one line");
    let mut line = cells(&l.lines[0]);
    let mut end = l.map.units(0).map(|u| u.col + u.width).max().unwrap_or(0);
    if md.starts_with("![") {
        // What follows the image is its last grapheme, `z`, if anything is.
        let close = line.iter().rposition(|(_, g)| g == "]").expect("a `]`");
        let mut added: Vec<(usize, String)> = line.drain(close..=close).collect();
        added.extend(line.drain(..8));
        let text: String = added.iter().map(|(_, g)| g.as_str()).collect();
        assert_eq!(text, "][image: ", "{md:?} shown");
        for &(col, _) in &added {
            assert_eq!(l.map.to_source(Cell { line: 0, col }), None, "{md:?}");
        }
        // The column after the alt text is that of the `]`.
        if close - 8 == line.len() {
            end = added[0].0;
        }
    }
    let got: Vec<&str> = line.iter().map(|(_, g)| g.as_str()).collect();
    let shown: Vec<&str> = want.iter().map(|(g, _)| *g).collect();
    assert_eq!(got, shown, "{md:?} shown");

    let got: Vec<(&str, Vec<Option<usize>>)> = line
        .iter()
        .enumerate()
        .map(|(i, (col, g))| {
            // A `]` taken out leaves a gap, which is not the grapheme's.
            let next = line.get(i + 1).map_or(end, |&(c, _)| c);
            let next = next.min(col + pathlamp_text::width_of(g, Default::default()).max(1));
            let offsets = (*col..next)
                .map(|col| l.map.to_source(Cell { line: 0, col }))
                .collect();
            (g.as_str(), offsets)
        })
        .collect();
    let expected: Vec<(&str, Vec<Option<usize>>)> = want
        .iter()
        .zip(&got)
        .map(|((g, range), (_, cols))| (*g, vec![Some(range.start); cols.len()]))
        .collect();
    assert_eq!(got, expected, "{md:?}: the source of each cell");

    for (g, range) in want {
        let first = want.iter().position(|(_, r)| r == range).map(|i| Cell {
            line: 0,
            col: line[i].0,
        });
        for offset in range.clone().filter(|&o| md.is_char_boundary(o)) {
            assert_eq!(
                l.map.to_cell(offset),
                first,
                "{md:?}: offset {offset} of {g:?}"
            );
        }
    }
}

/// `maps_at`, each source given as the text of `md` it is: the next
/// occurrence after the one before it, or, when empty, the same one.
fn maps(md: &str, want: &[(&str, &str)]) {
    let mut at = 0;
    let mut last = 0..0;
    let want: Vec<(&str, Range<usize>)> = want
        .iter()
        .map(|&(g, source)| {
            if !source.is_empty() {
                let start = at + md[at..].find(source).expect("the source of a grapheme");
                at = start + source.len();
                last = start..at;
            }
            (g, last.clone())
        })
        .collect();
    maps_at(md, &want);
}

// An entity in an image's alt text.

#[test]
fn an_entity_in_alt_text() {
    maps("![&copy;x](y)z", &[("©", "&copy;"), ("x", "x"), ("z", "z")]);
}

#[test]
fn an_entity_inside_alt_text() {
    maps(
        "![x &amp; w](y)z",
        &[
            ("x", "x"),
            (" ", " "),
            ("&", "&amp;"),
            (" ", " "),
            ("w", "w"),
            ("z", "z"),
        ],
    );
}

#[test]
fn an_entity_of_two_graphemes_in_alt_text() {
    maps(
        "![&fjlig;x](y)z",
        &[("f", "&fjlig;"), ("j", ""), ("x", "x"), ("z", "z")],
    );
}

// An entity shown as two graphemes.

#[test]
fn the_fj_ligature_entity() {
    maps(
        "&fjlig;bcd",
        &[
            ("f", "&fjlig;"),
            ("j", ""),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn the_thick_space_entity() {
    maps(
        "&ThickSpace;bcd",
        &[
            ("\u{205f}", "&ThickSpace;"),
            ("\u{200a}", ""),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

// A lone CR, and a NUL before a line ending, in a code span.

#[test]
fn a_lone_cr_in_a_code_span() {
    maps(
        "`a\rbcd`",
        &[("a", "a"), (" ", "\r"), ("b", "b"), ("c", "c"), ("d", "d")],
    );
}

#[test]
fn a_lone_cr_that_opens_a_code_span() {
    maps(
        "`\rbcd`",
        &[(" ", "\r"), ("b", "b"), ("c", "c"), ("d", "d")],
    );
}

#[test]
fn a_nul_before_a_newline_in_a_code_span() {
    maps(
        "`a\0\nbcd`",
        &[
            ("a", "a"),
            ("^", "\0"),
            ("@", ""),
            (" ", "\n"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn a_nul_before_a_crlf_in_a_code_span() {
    maps(
        "`a\0\r\nbcd`",
        &[
            ("a", "a"),
            ("^", "\0"),
            ("@", ""),
            (" ", "\r\n"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

// A NUL before a quote's or a bracket's mark in a code span: it is no
// blank, so nothing is stripped, and the space at the end is shown.

#[test]
fn a_nul_before_a_quote_mark_in_a_code_span() {
    maps("`\0> `", &[("^", "\0"), ("@", ""), (">", ">"), (" ", " ")]);
}

#[test]
fn a_nul_before_a_bracket_in_a_code_span() {
    maps("`\0] `", &[("^", "\0"), ("@", ""), ("]", "]"), (" ", " ")]);
}

// Two spaces before the text of a code span. CommonMark strips one space
// from each end, so of the two spaces at the start the first is stripped
// and the second is shown.

#[test]
fn two_spaces_before_the_text_of_a_code_span() {
    maps_at("`  a `", &[(" ", 2..3), ("a", 3..4)]);
}

#[test]
fn a_space_and_a_newline_at_the_start_of_a_code_span() {
    maps_at("` \na `", &[(" ", 2..3), ("a", 3..4)]);
}

/// The same span with nothing to strip at its end: both spaces are shown.
#[test]
fn two_spaces_that_are_both_shown() {
    maps_at("`  a`", &[(" ", 1..2), (" ", 2..3), ("a", 3..4)]);
}

// A link in an image's alt text, with decomposed accents.

#[test]
fn a_link_in_alt_text_with_the_accent_in_its_target_and_after_it() {
    let md = "![[s](ea\u{301}bcd)e\u{301}bcd](y)";
    maps_at(
        md,
        &[
            ("s", 3..4),
            ("e\u{301}", 14..17),
            ("b", 17..18),
            ("c", 18..19),
            ("d", 19..20),
        ],
    );
}

/// The `a` and the `u` shown are not the letters of the link's target.
#[test]
fn a_letter_after_a_link_in_alt_text_that_its_target_holds() {
    maps_at("![[a](u)u](y)", &[("a", 3..4), ("u", 8..9)]);
}

/// The backslash shown is the second one of the escape.
#[test]
fn an_escaped_backslash_first_in_alt_text() {
    maps_at("![\\\\a](y)", &[("\\", 3..4), ("a", 4..5)]);
}
