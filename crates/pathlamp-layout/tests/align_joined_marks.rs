//! A mark that joins another character as shown than in the source (a
//! prepended mark before an escape or an entity, a spacing mark after a
//! newline that a code span shows as a space): the grapheme shown is not
//! in the source as it stands, and it and all after it still map to their
//! own source. The grapheme's own source is every piece it is made of, so
//! its cells map to the start of the first one, and every offset in any
//! of them maps to it.

mod common;

use common::{cells, doc, lay};
use pathlamp_layout::{Cell, Layout};

/// Lay `md` out on one line and check that line grapheme by grapheme
/// against `want`: each grapheme shown with the bytes of `md` it came
/// from, the pieces in source order. Every cell of a grapheme maps to
/// the start of its source, and every offset of its source to its first
/// cell.
fn maps(md: &str, want: &[(&str, &str)]) {
    let l = lay(&doc(md));
    assert_eq!(l.lines.len(), 1, "{md:?} is one line");
    let shown: Vec<&str> = want.iter().map(|&(g, _)| g).collect();
    let line = cells(&l.lines[0]);
    let got: Vec<&str> = line.iter().map(|(_, g)| g.as_str()).collect();
    assert_eq!(got, shown, "{md:?} shown");

    let mut at = 0;
    let true_places: Vec<(&str, usize, usize)> = want
        .iter()
        .map(|&(g, source)| {
            let start = at + md[at..].find(source).expect("the source of a grapheme");
            at = start + source.len();
            (g, start, at)
        })
        .collect();

    let got: Vec<(&str, Vec<Option<usize>>)> = sources(&l, &line);
    let expected: Vec<(&str, Vec<Option<usize>>)> = true_places
        .iter()
        .zip(&got)
        .map(|(&(g, start, _), (_, cols))| (g, vec![Some(start); cols.len()]))
        .collect();
    assert_eq!(got, expected, "{md:?}: the source of each cell");

    for (&(col, _), &(g, start, end)) in line.iter().zip(&true_places) {
        for offset in (start..end).filter(|&o| md.is_char_boundary(o)) {
            assert_eq!(
                l.map.to_cell(offset),
                Some(Cell { line: 0, col }),
                "{md:?}: offset {offset} of {g:?}"
            );
        }
    }
}

/// Each grapheme of the line with the source offset of each of its cells.
fn sources<'a>(l: &Layout, line: &'a [(usize, String)]) -> Vec<(&'a str, Vec<Option<usize>>)> {
    let end = l.map.units(0).map(|u| u.col + u.width).max().unwrap_or(0);
    line.iter()
        .enumerate()
        .map(|(i, (col, g))| {
            let next = line.get(i + 1).map_or(end, |&(c, _)| c);
            let offsets = (*col..next)
                .map(|col| l.map.to_source(Cell { line: 0, col }))
                .collect();
            (g.as_str(), offsets)
        })
        .collect()
}

#[test]
fn a_prepended_mark_before_an_escape() {
    maps(
        "\u{600}\\_bcd",
        &[
            ("\u{600}_", "\u{600}\\_"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn a_prepended_mark_before_an_entity() {
    maps(
        "\u{600}&copy;bcd",
        &[
            ("\u{600}©", "\u{600}&copy;"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn a_prepended_mark_before_an_entity_followed_by_the_letters_of_its_name() {
    maps(
        "\u{600}&amp;amp",
        &[
            ("\u{600}&", "\u{600}&amp;"),
            ("a", "a"),
            ("m", "m"),
            ("p", "p"),
        ],
    );
}

#[test]
fn a_spacing_mark_first_on_the_second_line_of_a_code_span() {
    maps(
        "`a\n\u{9cb}bcd`",
        &[
            ("a", "a"),
            (" \u{9cb}", "\n\u{9cb}"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn a_spacing_mark_first_on_the_second_line_of_a_code_span_with_crlf() {
    maps(
        "`a\r\n\u{9cb}bcd`",
        &[
            ("a", "a"),
            (" \u{9cb}", "\r\n\u{9cb}"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn a_spacing_mark_after_a_newline_that_opens_a_code_span() {
    maps(
        "`\n\u{9cb}bcd`",
        &[
            (" \u{9cb}", "\n\u{9cb}"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn a_spacing_mark_after_an_indented_newline_in_a_code_span() {
    maps(
        "`a\n\t\u{9cb}bcd`",
        &[
            ("a", "a"),
            (" \u{9cb}", "\n\t\u{9cb}"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

// The same texts without the mark.

#[test]
fn an_escape_without_the_mark() {
    maps("\\_bcd", &[("_", "_"), ("b", "b"), ("c", "c"), ("d", "d")]);
}

#[test]
fn an_entity_without_the_mark() {
    maps(
        "&copy;bcd",
        &[("©", "&copy;"), ("b", "b"), ("c", "c"), ("d", "d")],
    );
}

#[test]
fn an_entity_followed_by_the_letters_of_its_name_without_the_mark() {
    maps(
        "&amp;amp",
        &[("&", "&amp;"), ("a", "a"), ("m", "m"), ("p", "p")],
    );
}

#[test]
fn a_code_span_of_two_lines_without_the_mark() {
    maps(
        "`a\nbcd`",
        &[("a", "a"), (" ", "\n"), ("b", "b"), ("c", "c"), ("d", "d")],
    );
}

#[test]
fn a_code_span_of_two_lines_without_the_mark_with_crlf() {
    maps(
        "`a\r\nbcd`",
        &[
            ("a", "a"),
            (" ", "\r\n"),
            ("b", "b"),
            ("c", "c"),
            ("d", "d"),
        ],
    );
}

#[test]
fn a_code_span_opened_by_a_newline_without_the_mark() {
    maps(
        "`\nbcd`",
        &[(" ", "\n"), ("b", "b"), ("c", "c"), ("d", "d")],
    );
}

#[test]
fn an_indented_newline_in_a_code_span_without_the_mark() {
    maps(
        "`a\n\tbcd`",
        &[("a", "a"), (" ", "\n"), ("b", "b"), ("c", "c"), ("d", "d")],
    );
}
