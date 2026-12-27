//! How much is sent and asked for: each picture once, those that came on the
//! screen, and nothing for a scroll there and back.

use std::collections::BTreeSet;

use pathlamp_tui::Size;
use serde_json::json;

use crate::viewer::{SMALL, Setup, TOLD, Viewer, look, many, right, whole};

/// Has the height of a screen that shows some formulas of many.
const LOW: Size = Size {
    width: 60,
    height: 24,
};

fn pictures(viewer: &Viewer) -> BTreeSet<u64> {
    let shown = viewer.shown();
    shown.into_iter().map(|one| one.picture).collect()
}

#[test]
fn of_three_formulas_two_of_them_alike_two_pictures_are_sent() {
    let text = "$$\nx^2\n$$\n\n```math\ny\n```\n\n> $$\n> x^2\n> $$\n";
    let mut viewer = Viewer::drawn(text, Setup::default());
    let square = right("x^2", look(SMALL, TOLD));
    let y = right("y", look(SMALL, TOLD));
    let second = 1 + u32::from(square.rows) + 1;
    let third = second + u32::from(y.rows) + 1;
    let mut expected = [
        whole(&square, 1, 1),
        whole(&y, 1, second),
        // Right of the bar of the quote.
        whole(&square, 3, third),
    ];
    expected.sort();
    assert_eq!(viewer.shown(), expected);
    assert_eq!(viewer.reader.terminal.transfers(), 2);
    // Nor again for a frame in which they are the same.
    viewer.run("view.cursor", json!({"line": 5}));
    viewer.settle();
    assert_eq!(viewer.reader.terminal.transfers(), 2);
}

/// All of them are drawn when the reader scrolls.
#[test]
fn a_scroll_sends_those_that_came_on_the_screen_and_one_back_nothing() {
    let setup = Setup {
        size: LOW,
        ..Setup::default()
    };
    let mut viewer = Viewer::drawn(&many(200), setup);
    let mut sent = pictures(&viewer);
    assert!((2..10).contains(&sent.len()), "the premise: {sent:?}");
    assert_eq!(viewer.reader.terminal.transfers(), sent.len());
    let scroll = |unit: &str, count: i32| json!({"unit": unit, "count": count});
    for (unit, count) in [
        ("line", 3),
        ("page", 1),
        ("page", -1),
        ("line", -3),
        ("page", 1),
        ("line", 5),
        ("page", 1),
        ("page", -1),
    ] {
        let before = viewer.shown();
        viewer.run("view.scroll", scroll(unit, count));
        assert_ne!(viewer.shown(), before, "the premise: it scrolled");
        let shown = pictures(&viewer);
        assert!(shown.len() >= 2, "{shown:?}");
        sent.extend(shown);
        let transfers = viewer.reader.terminal.transfers();
        assert_eq!(transfers, sent.len(), "after {count} by the {unit}");
    }
}

/// `Session::bitmap` looks through all the blocks each time, so a turn asks
/// for those that it shows, and not for the two hundred.
#[test]
fn a_turn_asks_for_the_bitmaps_on_the_screen_only() {
    let setup = Setup {
        size: LOW,
        ..Setup::default()
    };
    let mut viewer = Viewer::drawn(&many(200), setup);
    for (method, params) in [
        ("view.scroll", json!({"unit": "line", "count": 1})),
        ("view.scroll", json!({"unit": "page", "count": 1})),
        ("view.goto", json!({"target": "line", "value": 700})),
        ("view.cursor", json!({"line": 701})),
        ("view.redraw", json!({})),
    ] {
        let before = viewer.view.session_mut().bitmaps_asked();
        viewer.run(method, params);
        let asked = viewer.view.session_mut().bitmaps_asked() - before;
        let shown = viewer.shown().len();
        assert!(shown >= 2, "{shown} after {method}");
        // Twice in a turn is still none for what is not seen.
        assert!(asked <= 3 * (shown + 1), "{asked} for {shown}, {method}");
    }
}
