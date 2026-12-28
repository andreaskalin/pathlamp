//! A document that is read again: a picture belongs to its formula, not to a
//! place in the text.

use serde_json::json;

use crate::viewer::{SMALL, Setup, TOLD, Viewer, look, right, whole};

fn text(formulas: &[&str]) -> String {
    let one = |tex: &&str| format!("$$\n{tex}\n$$\n\n");
    let all: String = formulas.iter().map(one).collect();
    format!("{all}below\n")
}

/// The pictures of `formulas`, one under another from the top.
fn placed(formulas: &[&str]) -> Vec<crate::terminal::Shown> {
    let mut y = 1;
    let mut placed = Vec::new();
    for tex in formulas {
        let bitmap = right(tex, look(SMALL, TOLD));
        placed.push(whole(&bitmap, 1, y));
        y += u32::from(bitmap.rows) + 1;
    }
    placed.sort();
    placed
}

/// The job that was begun ends after the text is another.
#[test]
fn a_formula_on_its_way_is_never_shown_in_the_new_text() {
    let held = Setup {
        open: false,
        ..Setup::default()
    };
    let mut viewer = Viewer::new(&text(&["a^2", "b"]), held);
    assert!(viewer.is_drawing(), "the premise");
    viewer.reload(&text(&["c_1", "b"]));
    assert_eq!(viewer.shown(), []);
    viewer.gate.open();
    let old = whole(&right("a^2", look(SMALL, TOLD)), 0, 0).picture;
    viewer.settle_with(|viewer| {
        let shown = viewer.shown();
        assert!(shown.iter().all(|one| one.picture != old), "the old one");
        assert!(!viewer.has_source("a^2"));
    });
    assert_eq!(viewer.shown(), placed(&["c_1", "b"]));
    assert!(!viewer.reader.terminal.has_fingerprint(old), "it was sent");
}

/// What is there is shown at once where it is now; what is new is its source
/// until it is drawn, never the picture that was in its place.
#[test]
fn after_a_reload_each_formula_has_its_own_picture_or_its_source() {
    let mut viewer = Viewer::drawn(&text(&["a^2", "b"]), Setup::default());
    assert_eq!(viewer.shown(), placed(&["a^2", "b"]));
    viewer.gate.shut();
    viewer.reload(&text(&["c_1", "a^2"]));
    let moved = right("a^2", look(SMALL, TOLD));
    // The source of the first has one row.
    assert_eq!(viewer.shown(), [whole(&moved, 1, 3)]);
    assert_eq!(viewer.body()[0], "$$ c_1 $$");
    viewer.gate.open();
    viewer.settle();
    assert_eq!(viewer.shown(), placed(&["c_1", "a^2"]));
    assert_eq!(viewer.reader.terminal.transfers(), 3, "a^2 was there");
    // The formulas are gone.
    viewer.reload("below\n");
    assert_eq!(viewer.shown(), []);
}

/// Another theme at that moment: neither the formula nor the ink is the old.
#[test]
fn a_reload_and_a_new_ink_together_show_nothing_old() {
    let mut viewer = Viewer::drawn(&text(&["a^2", "b"]), Setup::default());
    viewer.gate.shut();
    let theme = "[classes.\"math.block\"]\nfg = \"#405060\"\n";
    let theme = pathlamp_theme::Theme::from_toml(theme).unwrap();
    viewer.set_theme(theme);
    viewer.reload(&text(&["b", "a^2"]));
    assert_eq!(viewer.shown(), []);
    viewer.run("view.redraw", json!({}));
    assert_eq!(viewer.shown(), []);
    viewer.gate.open();
    viewer.settle();
    let ink = viewer.inks();
    assert_eq!(ink.len(), 2);
    assert!(
        ink.iter()
            .all(|ink| (ink.r, ink.g, ink.b) == (0x40, 0x50, 0x60))
    );
}
