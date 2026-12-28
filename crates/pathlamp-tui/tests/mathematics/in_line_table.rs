//! Formulas in the wrapped rows of a table (inline-formulas). Such a row is
//! many lines, and any of them can be the first on the screen: what is seen is
//! drawn, however many bytes of pictures are kept.

use pathlamp_tui::Size;
use serde_json::json;

use crate::viewer::{Setup, Viewer};

const TABLE: &str = "| words that go on and on $x$ | b |\n|---|---|\n\
    | words that are many here $y^2$ and more $x_1$ | many of the words that are here $z$ |\n\
    | a [link that is $u$ long](u.md) and *more of $v$* | $w$ is here, and so is $p$ |\n";

/// A viewer of the table in a small window that keeps no picture but those on the
/// screen, or all, and has drawn none.
fn viewer(keeps: bool) -> Viewer {
    let size = Size {
        width: 30,
        height: 8,
    };
    let setup = Setup {
        size,
        open: false,
        ..Setup::default()
    };
    let text = format!("{TABLE}\n{}", "end\n\n".repeat(20));
    let mut viewer = Viewer::new(&text, setup);
    if !keeps {
        viewer.view.session_mut().limit_pictures(0);
    }
    viewer
}

#[test]
fn on_every_line_of_a_wrapped_row_the_formulas_are_drawn() {
    let mut most = 0;
    for count in 0..16 {
        let [all, seen] = [true, false].map(|keeps| {
            let mut viewer = viewer(keeps);
            viewer.run("view.scroll", json!({"unit": "line", "count": count}));
            viewer.gate.open();
            viewer.settle();
            (viewer.body(), viewer.shown())
        });
        most = most.max(all.1.len());
        assert_eq!(seen, all, "scrolled by {count}");
    }
    assert!(most >= 3, "the premise: {most}");
}
