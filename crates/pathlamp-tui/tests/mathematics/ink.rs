//! The colour a formula is drawn in, as its pixels are on the terminal, and
//! that none in another colour, or for other cells, is seen for a moment.

use pathlamp_term::query::Rgb;
use pathlamp_term::{Background, Caps};
use pathlamp_theme::Theme;
use serde_json::json;

use crate::viewer::{
    DARK_GREY, LARGE, LIGHT_GREY, SMALL, Setup, TOLD, Viewer, caps, look, right, whole,
};

const TEX: &str = "\\frac{a}{b}";
const TEXT: &str = "above\n\n$$\n\\frac{a}{b}\n$$\n\nbelow\n";

const OTHER: Rgb = Rgb {
    r: 10,
    g: 120,
    b: 240,
};

const RGB: Rgb = Rgb {
    r: 0x40,
    g: 0x50,
    b: 0x60,
};

/// The theme for `background` whose class of a block formula is `class`.
fn theme(background: Background, class: &str) -> Theme {
    let base = match background {
        Background::Dark => "dark",
        Background::Light => "light",
    };
    let file = format!("base = \"{base}\"\n[classes.\"math.block\"]\n{class}\n");
    Theme::from_toml(&file).unwrap()
}

/// Has `viewer` show `theme` from its next frame on, and draws that.
#[track_caller]
fn show_theme(viewer: &mut Viewer, theme: Theme) {
    viewer.set_theme(theme);
    viewer.run("view.redraw", json!({}));
}

#[test]
fn the_ink_is_the_colour_of_the_theme_or_the_terminals_or_a_grey() {
    use Background::{Dark, Light};
    let rgb = "fg = \"#405060\"";
    let cases = [
        // The themes there are: `white` and `black`.
        (Dark, None, Some(TOLD), TOLD),
        (Light, None, Some(TOLD), TOLD),
        (Dark, None, None, LIGHT_GREY),
        (Light, None, None, DARK_GREY),
        // Another name, and no colour at all.
        (Dark, Some("fg = \"cyan\""), Some(TOLD), TOLD),
        (Light, Some("fg = \"cyan\""), None, DARK_GREY),
        (Dark, Some("bold = true"), Some(TOLD), TOLD),
        (Dark, Some("bold = true"), None, LIGHT_GREY),
        // One of the theme's own.
        (Dark, Some(rgb), Some(TOLD), RGB),
        (Light, Some(rgb), None, RGB),
    ];
    for (background, class, foreground, ink) in cases {
        let what = format!("{background:?}, {class:?}, {foreground:?}");
        let setup = Setup {
            caps: Caps {
                background,
                ..caps(SMALL)
            },
            foreground,
            ..Setup::default()
        };
        let mut viewer = Viewer::drawn(TEXT, setup);
        if let Some(class) = class {
            show_theme(&mut viewer, theme(background, class));
            viewer.settle();
        }
        assert_eq!(viewer.inks(), [ink], "{what}");
        let bitmap = right(TEX, look(SMALL, ink));
        assert_eq!(viewer.shown(), [whole(&bitmap, 1, 3)], "{what}");
    }
}

/// While the new picture is made the old one is not seen, and the room, which
/// will be as large, is empty: nothing in the text moves.
#[track_caller]
fn assert_changes_ink(viewer: &mut Viewer, ink: Rgb, change: impl FnOnce(&mut Viewer)) {
    let rows = viewer.rows();
    let below = rows.iter().position(|row| row == "below").unwrap();
    viewer.gate.shut();
    change(viewer);
    assert_eq!(viewer.shown(), [], "the old one is seen");
    let now = viewer.rows();
    assert_eq!(now[1..=below], rows[1..=below], "the text moved");
    viewer.gate.open();
    viewer.turn_until(|viewer| !viewer.shown().is_empty());
    let bitmap = right(TEX, look(SMALL, ink));
    assert_eq!(viewer.shown(), [whole(&bitmap, 1, 3)]);
    assert_eq!(viewer.inks(), [ink]);
    assert_eq!(viewer.rows()[1..=below], rows[1..=below]);
}

#[test]
fn another_theme_makes_the_pictures_anew_in_their_rooms() {
    let mut viewer = Viewer::drawn(TEXT, Setup::default());
    let class = |colour: &str| theme(Background::Dark, &format!("fg = \"{colour}\""));
    assert_changes_ink(&mut viewer, RGB, |viewer| {
        show_theme(viewer, class("#405060"));
    });
    assert_changes_ink(&mut viewer, OTHER, |viewer| {
        show_theme(viewer, class("#0a78f0"));
    });
    assert_changes_ink(&mut viewer, TOLD, |viewer| {
        show_theme(viewer, class("green"));
    });
    // One that gives the formula the same ink has nothing made anew.
    let (shown, jobs) = (viewer.shown(), viewer.drawings().len());
    show_theme(&mut viewer, class("red"));
    assert_eq!(viewer.shown(), shown);
    viewer.settle();
    assert_eq!(viewer.drawings().len(), jobs);
}

#[test]
fn another_colour_of_the_terminal_makes_the_pictures_anew() {
    let setup = Setup {
        foreground: None,
        ..Setup::default()
    };
    let mut viewer = Viewer::drawn(TEXT, setup);
    assert_eq!(viewer.inks(), [LIGHT_GREY]);
    // It answers late.
    assert_changes_ink(&mut viewer, TOLD, |viewer| {
        viewer.answer(&caps(SMALL), Some(TOLD));
    });
    assert_changes_ink(&mut viewer, OTHER, |viewer| {
        viewer.answer(&caps(SMALL), Some(OTHER));
    });
}

/// The answer that the background is light brings the theme for it.
#[test]
fn another_background_makes_the_pictures_anew_in_the_grey_for_it() {
    let setup = Setup {
        foreground: None,
        ..Setup::default()
    };
    let mut viewer = Viewer::drawn(TEXT, setup);
    for (background, ink) in [
        (Background::Light, DARK_GREY),
        (Background::Dark, LIGHT_GREY),
    ] {
        assert_changes_ink(&mut viewer, ink, |viewer| {
            viewer.on(&caps(SMALL), background, None);
        });
    }
}

/// How large the new picture is nobody knows before it is made, so its room
/// may be empty or have the source.
#[test]
fn another_size_of_a_cell_makes_the_pictures_anew() {
    let mut viewer = Viewer::drawn(TEXT, Setup::default());
    // Twice as large, one whose old pictures are no whole cells, and back.
    for cell in [LARGE, (10, 20), (18, 34), SMALL] {
        viewer.gate.shut();
        viewer.answer(&caps(cell), Some(TOLD));
        assert_eq!(viewer.shown(), [], "the old one is seen, {cell:?}");
        viewer.gate.open();
        viewer.turn_until(|viewer| !viewer.shown().is_empty());
        let bitmap = right(TEX, look(cell, TOLD));
        assert_eq!(viewer.shown(), [whole(&bitmap, 1, 3)], "{cell:?}");
        let below = 3 + usize::from(bitmap.rows) + 1;
        assert_eq!(viewer.rows()[below], "below", "{cell:?}");
    }
}

/// The edges of its room show the cursor and the selection, and not its ink.
#[test]
fn the_cursor_and_a_selection_leave_the_ink_alone() {
    let mut viewer = Viewer::drawn(TEXT, Setup::default());
    let (shown, jobs) = (viewer.shown(), viewer.drawings().len());
    let commands = [
        ("view.cursor", json!({"line": 4})),
        ("view.column", json!({"enabled": true})),
        ("sel.start", json!({"mode": "line"})),
        ("view.cursor", json!({"line": 7})),
    ];
    for (method, params) in commands {
        viewer.run(method, params);
        viewer.settle();
        assert_eq!(viewer.shown(), shown, "{method}");
    }
    assert_eq!(viewer.drawings().len(), jobs);
    assert_eq!(viewer.reader.terminal.transfers(), 1);
}
