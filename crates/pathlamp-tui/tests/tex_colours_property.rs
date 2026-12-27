//! For documents with formulas put at random among prices, shell variables
//! and ordinary markdown, the job changes the look of the TeX of the
//! formulas, to that of its classes, and of no other character on the screen
//! but code (markdown 6, tex-colours). In both views.

mod source_colours_common;
mod tex_colours_common;
#[path = "../../../test-support/formulas.rs"]
mod written;

use std::cell::RefCell;

use pathlamp_term::ColorDepth;
use pathlamp_theme::Underline;
use pathlamp_tui::Size;
use proptest::prelude::*;
use source_colours_common::gate::Gate;
use source_colours_common::*;
use tex_colours_common::tex_classes::{Classes, Reader};
use written::documents;

/// The line of code of the documents that are written.
const CODE: &str = "echo $A$ $x$";

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    #[test]
    fn only_the_tex_of_formulas_is_painted_by_the_job(
        written in documents(),
        width in 24u16..90,
        theme in prop::sample::select(THEMES.to_vec()),
    ) {
        thread_local!(static READER: RefCell<Reader> = RefCell::default());
        let md = &written.md;
        let mut classes = Classes::new();
        READER.with_borrow_mut(|reader| {
            for formula in &written.formulas {
                classes.extend(reader.formula(md, formula.source.clone(), &formula.tex));
            }
        });
        let gate = Gate::default();
        gate.close();
        let hook = gate.hook();
        let size = Size { width, height: 90 };
        let colours = caps(ColorDepth::Rgb);
        let mut v = viewer_prepared(&[("doc.md", md)], colours, size, |session| {
            session.hold_highlighting(hook);
        });
        v.theme(theme);
        let mut before = Vec::new();
        for _ in 0..2 {
            before.push(v.cells());
            v.ok("view.format", serde_json::json!({}));
        }
        gate.open();
        v.settle();
        for before in before {
            let after = v.cells();
            prop_assert_eq!(before.len(), after.len());
            for (was, is) in before.iter().zip(&after) {
                prop_assert_eq!((was.at, &was.text), (is.at, &is.text));
                let in_code = md.match_indices(CODE).any(|(at, _)| (at..at + CODE.len()).contains(&is.at));
                if in_code {
                    continue;
                }
                let mut expected = was.style;
                if let Some(class) = classes.get(&is.at) {
                    let linked = was.style.underline != Underline::None;
                    expected = look(theme, &format!("{class}{}", if linked { "+link" } else { "" }));
                    if is.on_cursor {
                        expected = on_cursor(expected);
                    }
                }
                prop_assert_eq!(is.style, expected, "{:?} at {} of {:?}", &is.text, is.at, md);
            }
            v.ok("view.format", serde_json::json!({}));
        }
    }
}
