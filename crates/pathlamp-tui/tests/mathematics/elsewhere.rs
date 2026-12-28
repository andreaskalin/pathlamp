//! What is shown in the document's place, or over it: each document has its
//! own pictures, and a help or a list of results none.

use serde_json::json;

use crate::viewer::{SMALL, Setup, TOLD, Viewer, look, right, whole};

const TEXT: &str = "above\n\n$$\na^2\n$$\n\nbelow\n";
const OTHER: &str = "$$\n\\sqrt{x}\n$$\n\nother\n";

#[test]
fn another_document_has_its_own_pictures_and_the_first_has_its_own_again() {
    let mut viewer = Viewer::drawn(TEXT, Setup::default());
    let first = [whole(&right("a^2", look(SMALL, TOLD)), 1, 3)];
    assert_eq!(viewer.shown(), first);
    let other = viewer.write("other.md", OTHER);
    let second = [whole(&right("\\sqrt{x}", look(SMALL, TOLD)), 1, 1)];
    viewer.gate.shut();
    viewer.run("doc.open", json!({"path": other}));
    assert_eq!(viewer.shown(), [], "those of the first are seen");
    viewer.gate.open();
    viewer.settle();
    assert_eq!(viewer.shown(), second);
    viewer.gate.shut();
    // There is nothing to draw any more.
    for (method, shown) in [
        ("nav.back", &first),
        ("nav.forward", &second),
        ("nav.back", &first),
    ] {
        viewer.run(method, json!({}));
        assert_eq!(viewer.shown(), shown, "{method}");
    }
}

#[test]
fn a_help_and_a_list_of_results_have_no_pictures_and_the_document_has_them_after() {
    let mut viewer = Viewer::drawn(TEXT, Setup::default());
    let first = [whole(&right("a^2", look(SMALL, TOLD)), 1, 3)];
    assert_eq!(viewer.shown(), first);
    for (method, params) in [
        ("help.open", json!({})),
        ("search.filter_lines", json!({"pattern": "a"})),
    ] {
        viewer.run(method, params);
        viewer.settle_with(|viewer| assert_eq!(viewer.shown(), []));
        viewer.run("nav.back", json!({}));
        assert_eq!(viewer.shown(), first, "after {method}");
    }
}

/// The ink has changed while the other document was shown.
#[test]
fn a_document_that_was_away_meanwhile_has_the_ink_of_now() {
    let mut viewer = Viewer::drawn(TEXT, Setup::default());
    viewer.run("help.open", json!({}));
    viewer.answer(&crate::viewer::caps(SMALL), None);
    viewer.gate.shut();
    viewer.run("nav.back", json!({}));
    assert_eq!(viewer.shown(), [], "the old one is seen");
    viewer.gate.open();
    viewer.settle();
    assert_eq!(viewer.inks(), [crate::viewer::LIGHT_GREY]);
}
