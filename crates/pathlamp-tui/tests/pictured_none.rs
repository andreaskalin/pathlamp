//! What pictures in a document leave as it was (markdown 6,
//! room-for-pictures): a formula in a terminal without pictures, and one that
//! has none, is its source, and a search in it is one in any other text.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 30,
    height: 16,
};

const TEXT: &str = "\
above

$$Alpha + Beta$$

> ```math
> Gamma = Delta
> ```

below
";

fn viewers() -> [(&'static str, Viewer); 3] {
    let with = |draw, pictures| {
        let setup = Setup {
            size: SIZE,
            draw,
            pictures,
            ..Setup::default()
        };
        let mut v = viewer(TEXT, setup);
        settle(&mut v.view);
        v
    };
    [
        ("without pictures", with(true, None)),
        ("nothing drawn", with(false, None)),
        (
            "no picture of these",
            with(true, Some(Pictures::of([("x", (10, 3))]))),
        ),
    ]
}

/// The rows with text on them, without the blanks at their ends.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let rows = body(view).into_iter().map(|row| row.trim_end().to_owned());
    rows.take(9).collect()
}

fn mark(row: usize, text: &str) -> (usize, String) {
    (row, text.to_owned())
}

#[test]
fn a_formula_without_a_picture_is_shown_as_it_was() {
    for (what, mut v) in viewers() {
        let expected = [
            "above",
            "",
            "$$Alpha + Beta$$",
            "",
            "│ ┌ math ────────────────────┐",
            "│ │ Gamma = Delta            │",
            "│ └──────────────────────────┘",
            "",
            "below",
        ];
        assert_eq!(rows(&mut v.view), expected, "{what}");
        assert_eq!(pictures_on(&mut v.view), [], "{what}");
    }
}

/// The match is marked where it is, nothing is opened, and the clear leaves
/// the document as it is.
#[test]
fn a_search_in_a_formula_without_a_picture_is_what_it_was() {
    for on in [false, true] {
        for (what, mut v) in viewers() {
            let what = format!("{what}, the cursor mode {on}");
            let view = &mut v.view;
            cursor_mode(view, on);
            let before = rows(view);
            key(view, "/");
            typed(view, "Beta");
            assert_eq!(rows(view), before, "{what}: typed");
            key(view, "enter");
            assert_eq!(rows(view), before, "{what}");
            assert_eq!(marks(view), [mark(2, "Beta")], "{what}");
            assert_eq!((cursor(view), screen_row(view)), (3, 2), "{what}");
            ok(view, "view.cursor", json!({"line": 1}));
            found(view, "Alpha|Delta|below");
            let all = [mark(2, "Alpha"), mark(5, "Delta"), mark(8, "below")];
            for (line, row) in [(3, 2), (6, 5), (9, 8), (3, 2)] {
                assert_eq!((cursor(view), screen_row(view)), (line, row), "{what}");
                assert_eq!(rows(view), before, "{what}");
                assert_eq!(marks(view), all, "{what}");
                key(view, "n");
            }
            let at = cursor(view);
            run(view, "search.clear");
            assert_eq!((rows(view), cursor(view)), (before, at), "{what}: cleared");
            // The cursor of the cursor mode is a cell of this kind.
            assert_eq!(marks(view).len(), usize::from(on), "{what}: cleared");
        }
    }
}
