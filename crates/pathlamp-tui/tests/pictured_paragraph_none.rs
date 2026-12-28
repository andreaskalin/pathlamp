//! What the pictures of formulas in a paragraph leave as it was (markdown 6,
//! formula-in-a-paragraph): a paragraph where there are none, and a formula
//! that is not on lines of its own.

mod draw_common;
mod drawn_copy_common;
mod drawn_search_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::copying_with;
use drawn_search_common::{found, marks, run};
use mouse_select_common::{copied, sel_range, set};
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const TEXT: &str = "\
Red words
$$Alpha + Beta$$
Green words

> $$
> Gamma
> $$
> Blue
";

fn viewers(text: &str, pictures: &Pictures) -> [(&'static str, Viewer); 3] {
    let with = |draw, pictures| {
        let size = Size {
            width: 60,
            height: 16,
        };
        let setup = Setup {
            size,
            draw,
            pictures,
            ..Setup::default()
        };
        let mut v = copying_with(text, setup);
        settle(&mut v.view);
        v
    };
    [
        ("without pictures", with(true, None)),
        ("nothing drawn", with(false, Some(pictures.clone()))),
        (
            "no picture of these",
            with(true, Some(Pictures::of([("x", (10, 3))]))),
        ),
    ]
}

/// The rows with text on them, without the blanks at their ends.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let rows = body(view).into_iter().map(|row| row.trim_end().to_owned());
    rows.take(3).collect()
}

/// It is one text, a search in a formula opens nothing, and any part of it is
/// selected, by itself.
#[test]
fn a_paragraph_without_pictures_is_text() {
    let pictures = Pictures::of([("Alpha + Beta", (9, 3)), ("Gamma", (5, 2))]);
    let expected = [
        "Red words $$Alpha + Beta$$ Green words",
        "",
        "│ $$ Gamma $$ Blue",
    ];
    for (what, mut v) in viewers(TEXT, &pictures) {
        let view = &mut v.view;
        assert_eq!(rows(view), expected, "{what}");
        assert_eq!(pictures_on(view), [], "{what}");
        found(view, "Beta|Gamma");
        for _ in 0..3 {
            assert_eq!(rows(view), expected, "{what}: a search");
            let all = [(0, "Beta".to_owned()), (2, "Gamma".to_owned())];
            assert_eq!(marks(view), all, "{what}");
            key(view, "n");
        }
        run(view, "search.clear");
        assert_eq!(rows(view), expected, "{what}: cleared");
        let at = TEXT.find("Beta").unwrap();
        set(view, at, at + 4);
        assert_eq!(sel_range(view), Some((at, at + 4)), "{what}");
        key(view, "y");
        assert_eq!(copied().pop().unwrap(), "Beta", "{what}");
        ok(view, "sel.clear", json!({}));
        ok(view, "view.cursor", json!({"line": 1}));
        key(view, "Y");
        assert_eq!(copied().pop().unwrap(), "Red words", "{what}");
    }
}

/// Text beside it on its line, a full stop, other markup, a heading, a cell.
#[test]
fn a_formula_that_is_not_on_lines_of_its_own_stays_in_its_text() {
    let given = Pictures::of([("x", (9, 3))]);
    for (text, row, shown) in [
        ("so $$x$$\nand on\n", 0, "so $$x$$ and on"),
        ("above\n$$x$$.\nbelow\n", 0, "above $$x$$. below"),
        ("above\n$$x$$ is\nbelow\n", 0, "above $$x$$ is below"),
        ("*above\n$$x$$\nbelow*\n", 0, "above $$x$$ below"),
        ("above\n[$$x$$](u)\nbelow\n", 0, "above $$x$$ below"),
        ("above\n$x$\nbelow\n", 0, "above $x$ below"),
        ("above\n$$x$$\n---\n", 0, "## above $$x$$"),
        ("| a |\n|---|\n| $$x$$ |\n", 2, " $$x$$"),
    ] {
        let setup = Setup {
            pictures: Some(given.clone()),
            ..Setup::default()
        };
        let mut v = viewer(text, setup);
        let view = &mut v.view;
        for _ in 0..2 {
            settle(view);
            assert_eq!(pictures_on(view), [], "{text:?}");
            assert_eq!(rows(view)[row], shown, "{text:?}");
            found(view, "x");
        }
        assert_eq!(marks(view).len(), 1, "{text:?}");
    }
}
