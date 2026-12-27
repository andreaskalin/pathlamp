//! Shared by the tests of the colours of TeX on the screen (markdown 6,
//! tex-colours): where in a file each class of a formula is to be seen, in
//! either view of it. What the classes are is asked of the highlighter, by
//! what a fence of `latex` has for the same TeX between dollar signs
//! ([`Reader`]).
#![allow(dead_code)]

#[path = "../../../../test-support/tex_classes.rs"]
pub mod tex_classes;

use std::collections::BTreeMap;
use std::ops::Range;

use crate::source_colours_common::*;
use tex_classes::{Reader, places};

/// A formula of a text.
#[derive(Debug, Clone, Copy)]
pub struct Formula<'t> {
    /// All that is written of it, which the text has once.
    pub written: &'t str,
    pub tex: &'t str,
    /// The class of its marks, and of the TeX that has none of LaTeX's:
    /// `math.inline`, with `+link` after it in a link.
    pub class: &'t str,
}

/// A formula in text.
pub fn inline<'t>(written: &'t str, tex: &'t str) -> Formula<'t> {
    let class = "math.inline";
    Formula {
        written,
        tex,
        class,
    }
}

/// A formula that is a block.
pub fn block<'t>(written: &'t str, tex: &'t str) -> Formula<'t> {
    let class = "math.block";
    Formula {
        written,
        tex,
        class,
    }
}

/// The bytes of the formula at `source` in `text` that have a class, and
/// which: its marks and its TeX. What a container has before its lines has
/// none, nor have the lines of a fence, which are its frame.
pub fn bytes_of(
    reader: &mut Reader,
    text: &str,
    source: Range<usize>,
    tex: &str,
    class: &str,
) -> BTreeMap<usize, String> {
    let written = &text[source.clone()];
    let link = if class.ends_with("+link") {
        "+link"
    } else {
        ""
    };
    let mut found = BTreeMap::new();
    let marks = marks(written);
    let ends = [
        source.start..source.start + marks,
        source.end - marks..source.end,
    ];
    let tex_bytes = places(text, source.clone(), tex);
    for at in ends
        .into_iter()
        .chain(tex_bytes.into_iter().map(|(_, at)| at))
    {
        found.extend(at.map(|at| (at, class.to_owned())));
    }
    for (at, token) in reader.formula(text, source, tex) {
        found.insert(at, format!("{token}{link}"));
    }
    found
}

/// How many bytes the marks at each end of `written` have, if they are of the
/// formula's class.
fn marks(written: &str) -> usize {
    let run = |text: &str, of: char| text.len() - text.trim_start_matches(of).len();
    match run(written, '$') {
        1 => 1 + run(&written[1..], '`'),
        dollars => dollars.min(2),
    }
}

/// The places of `formulas` in `text`, a byte each.
#[track_caller]
pub fn places_of_formulas(text: &str, formulas: &[Formula<'_>]) -> Vec<Place> {
    let mut reader = Reader::default();
    let mut found = Vec::new();
    for formula in formulas {
        let source = place_of(text, formula.written);
        let bytes = bytes_of(&mut reader, text, source, formula.tex, formula.class);
        found.extend(bytes.into_iter().map(|(at, class)| (at..at + 1, class)));
    }
    found
}

/// In both themes and both views `formulas` are painted in the colours of
/// their TeX over their own class, which their marks have, and all else of
/// `text` as `pieces` say, or plain ([`assert_colours`]).
#[track_caller]
pub fn assert_tex(text: &str, pieces: &[(&str, &str)], formulas: &[Formula<'_>]) {
    let of_formulas = places_of_formulas(text, formulas);
    let mut places = places_of(text, pieces);
    places.extend(of_formulas.iter().cloned());
    let tokens = |(_, class): &&Place| class.starts_with("token.");
    assert!(
        of_formulas.iter().any(|place| tokens(&place)),
        "the premise"
    );
    assert_colours_at(text, &places, |rendered, theme| {
        assert_formulas_painted(rendered, theme, text, &of_formulas);
    });
}

/// The view, either of them, shows all of `places`, a byte each, and in their
/// looks. Of a bar in a table and its backslash the rendered view shows one.
#[track_caller]
pub fn assert_formulas_painted(v: &mut Viewer, theme: &str, text: &str, places: &[Place]) {
    let drawn = v.drawn();
    let is_bar = |at: usize| text.as_bytes()[at..].starts_with(b"\\|");
    for (place, class) in places {
        let at = place.start;
        // Of a character of several bytes the first has its cell.
        let c = text.get(at..).and_then(|rest| rest.chars().next());
        if c.is_none_or(|c| c.is_whitespace() || c == '\u{301}') {
            continue;
        }
        let beside = if is_bar(at) {
            drawn.get(&(at + 1))
        } else if at > 0 && is_bar(at - 1) {
            drawn.get(&(at - 1))
        } else {
            None
        };
        let Some(cell) = drawn.get(&at).or(beside) else {
            panic!("{c:?} at {at} is not on the screen: {:#?}", v.screen());
        };
        let mut expected = look(theme, class);
        if cell.on_cursor {
            expected = on_cursor(expected);
        }
        assert_eq!(
            cell.style,
            expected,
            "{c:?} at {at} should be {class} in {theme}: {:#?}",
            v.screen()
        );
    }
}
