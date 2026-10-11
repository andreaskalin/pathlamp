//! Property: for any markdown document, the theme draws every run
//! with a link underlined, and no run without one gains an underline
//! its class does not have.

mod common;

use codeless_layout::{Glyphs, LayoutOptions, layout};
use codeless_theme::{Theme, Underline};
use common::doc;
use proptest::prelude::*;

fn markdown() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => "[a-z]{1,5}".boxed(),
        3 => Just(" ".to_string()).boxed(),
        2 => Just("*".to_string()).boxed(),
        2 => Just("**".to_string()).boxed(),
        2 => Just("~~".to_string()).boxed(),
        2 => Just("`".to_string()).boxed(),
        3 => Just("[".to_string()).boxed(),
        3 => Just("](a.md)".to_string()).boxed(),
        1 => Just("<https://example.com>".to_string()).boxed(),
        1 => Just("![i](p.png)".to_string()).boxed(),
        1 => Just("[^1]\n\n[^1]: n\n".to_string()).boxed(),
        1 => Just("# ".to_string()).boxed(),
        1 => Just("> ".to_string()).boxed(),
        1 => Just("- ".to_string()).boxed(),
        2 => Just("\n".to_string()).boxed(),
        1 => Just("\n\n".to_string()).boxed(),
    ];
    prop::collection::vec(piece, 0..30).prop_map(|v| v.concat())
}

proptest! {
    #[test]
    fn a_linked_run_is_underlined_and_an_unlinked_one_is_its_class(md in markdown(), dark in any::<bool>()) {
        let theme = Theme::builtin(if dark { "dark" } else { "light" }).unwrap();
        let laid = layout(&doc(&md), 30, &LayoutOptions::default(), Glyphs::Unicode);
        for run in laid.lines.iter().flat_map(|l| &l.runs) {
            let drawn = theme.resolve_run(&run.class, run.link.is_some());
            if run.link.is_some() {
                prop_assert_ne!(drawn.underline, Underline::None, "{:?}", run);
            } else {
                prop_assert_eq!(drawn, theme.resolve(&run.class), "{:?}", run);
            }
        }
    }
}
