//! `line_units` (release 2, long-line-not-ascii-heights): the graphemes
//! of a line in order, as a walk over them gives them, runs of printable
//! ASCII together, each other grapheme with its width when it is shown
//! as itself. Over printable ASCII and every kind of character the
//! segmentation rules treat apart: combining and spacing marks, joiners,
//! prepended marks, regional indicators, Hangul jamo and syllables, an
//! Indic conjunct, emoji sequences, controls, line endings, and
//! characters sanitising replaces.

use pathlamp_text::{
    AmbiguousWidth, LineUnit, WidthOptions, grapheme_width, graphemes, line_units, sanitise,
};
use proptest::prelude::*;
use std::borrow::Cow;

/// The graphemes of `text` as `line_units` gives them, a run of
/// printable ASCII byte by byte, each with the width it is given (1 for
/// a byte of a run).
fn walked(text: &str, options: WidthOptions) -> Vec<(String, Option<usize>)> {
    let mut out = Vec::new();
    line_units(text, options, &mut |unit| match unit {
        LineUnit::Plain(run) => {
            assert!(!run.is_empty(), "an empty run");
            for byte in run.bytes() {
                assert!(matches!(byte, b' '..=b'~'), "{run:?} is printable ASCII");
                out.push(((byte as char).to_string(), Some(1)));
            }
        }
        LineUnit::Grapheme(g, width) => out.push((g.to_string(), width)),
    });
    out
}

/// The graphemes of `text`, each with its width when it is shown as
/// itself.
fn expected(text: &str, options: WidthOptions) -> Vec<(String, Option<usize>)> {
    graphemes(text)
        .map(|g| {
            let itself = g != "\t" && matches!(sanitise(g), Cow::Borrowed(_));
            (g.to_string(), itself.then(|| grapheme_width(g, options)))
        })
        .collect()
}

fn atom() -> impl Strategy<Value = String> {
    let lit = |s: &'static str| Just(s.to_string()).boxed();
    prop_oneof![
        6 => "[ -~]{1,6}".boxed(),
        2 => lit("\t"),
        2 => lit("\u{301}"),
        1 => lit("\u{903}"),
        1 => lit("\u{200d}"),
        1 => lit("\u{600}"),
        2 => lit("\u{1f1f8}"),
        1 => lit("\u{1100}"),
        1 => lit("\u{1161}"),
        1 => lit("\u{11a8}"),
        1 => lit("\u{ac00}"),
        1 => lit("\u{915}\u{94d}\u{937}"),
        1 => lit("\u{915}"),
        1 => lit("\u{94d}"),
        2 => lit("\u{1f468}"),
        1 => lit("\u{1f3fb}"),
        1 => lit("\u{fe0f}"),
        2 => lit("\u{6f22}"),
        2 => lit("\u{e9}"),
        1 => lit("\u{b1}"),
        1 => lit("\u{2026}"),
        1 => lit("\u{202e}"),
        1 => lit("\u{200b}"),
        1 => lit("\u{ad}"),
        1 => lit("\u{85}"),
        1 => lit("\x1b"),
        1 => lit("\x7f"),
        1 => lit("\r"),
        1 => lit("\n"),
        1 => lit("\u{e0041}"),
        1 => lit("\u{ff9e}"),
        1 => lit("\u{3099}"),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn a_line_walks_as_its_graphemes(
        atoms in prop::collection::vec(atom(), 0..40),
        wide in any::<bool>(),
    ) {
        let text = atoms.concat();
        let options = WidthOptions {
            ambiguous: if wide { AmbiguousWidth::Wide } else { AmbiguousWidth::Narrow },
        };
        prop_assert_eq!(walked(&text, options), expected(&text, options), "{:?}", text);
    }
}

#[test]
fn a_run_of_printable_ascii_is_one_unit() {
    let mut units = Vec::new();
    line_units("caf\u{e9} the\tdog", WidthOptions::default(), &mut |unit| {
        units.push(unit)
    });
    assert_eq!(
        units,
        [
            LineUnit::Plain("caf"),
            LineUnit::Grapheme("\u{e9}", Some(1)),
            LineUnit::Plain(" the"),
            LineUnit::Grapheme("\t", None),
            LineUnit::Plain("dog"),
        ]
    );
}

#[test]
fn the_letter_a_mark_joins_is_not_in_a_run() {
    let mut units = Vec::new();
    line_units("abe\u{301}", WidthOptions::default(), &mut |unit| {
        units.push(unit)
    });
    assert_eq!(
        units,
        [
            LineUnit::Plain("ab"),
            LineUnit::Grapheme("e\u{301}", Some(1))
        ]
    );
}
