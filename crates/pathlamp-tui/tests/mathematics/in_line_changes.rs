//! What becomes of the formulas within the lines of a text (inline-formulas)
//! when they are selected or searched, and when the ink, the font or the text
//! is another.

use pathlamp_term::query::Rgb;
use pathlamp_term::{Background, Caps};
use pathlamp_theme::Theme;
use ratatui::style::Modifier;
use serde_json::json;

use crate::in_line::{SENTENCE, assert_as_letters};
use crate::terminal::Shown;
use crate::viewer::{
    DARK_GREY, LARGE, LIGHT_GREY, SIZE, SMALL, Setup, TOLD, Viewer, caps, in_line, look, whole,
};

// ---- Selected, and searched ----

#[test]
fn a_selection_over_a_formula_has_its_source_with_the_dollar_signs() {
    let text = "Of $x_1$ and $y^2$ here\n";
    let mut viewer = Viewer::drawn(text, Setup::default());
    let shown = viewer.shown();
    let x = in_line("x_1", look(SMALL, TOLD));
    let its_cells = 3..3 + x.cols;
    let (jobs, transfers) = (viewer.drawings(), viewer.reader.terminal.transfers());
    assert_eq!((shown.len(), transfers), (2, 2), "the premise");
    for (start, end, selected) in [
        (4, 5, "$x_1$"),
        (0, 4, "Of $x_1$"),
        (7, 14, "$x_1$ and $y^2$"),
        (0, text.len(), text),
    ] {
        let range = json!({"start": {"offset": start}, "end": {"offset": end}});
        viewer.run("sel.set", json!({"range": range}));
        let got = viewer.run("sel.get", json!({}));
        assert_eq!(got["text"], selected, "{start} to {end}");
        let screen = viewer.screen();
        for x in 0..12 {
            let modifier = screen.buffer[(x, 1)].modifier;
            let is_on = modifier.contains(Modifier::UNDERLINED);
            let is_other = selected.contains('y') && x > its_cells.end;
            assert!(
                is_other || is_on == its_cells.contains(&x),
                "the cell {x}, {start} to {end}"
            );
        }
        assert_eq!(viewer.shown(), shown, "{start} to {end}");
    }
    viewer.settle();
    assert_eq!(viewer.drawings(), jobs);
    assert_eq!(viewer.reader.terminal.transfers(), transfers);
}

#[test]
fn a_search_into_a_formula_shows_its_source_until_it_is_cleared() {
    let text = "Of $\\alpha_1$ and $\\beta^2$ here\n";
    let mut viewer = Viewer::drawn(text, Setup::default());
    let shown = viewer.shown();
    assert_eq!(shown.len(), 2, "the premise");
    let jobs = viewer.drawings();
    for (pattern, sources) in [
        ("alpha", [true, false]),
        ("beta", [false, true]),
        ("here", [false, false]),
    ] {
        let find = json!({"pattern": pattern, "mode": "plain"});
        viewer.run("search.start", find);
        viewer.settle();
        let found = ["$\\alpha_1$", "$\\beta^2$"].map(|source| viewer.has_source(source));
        assert_eq!(found, sources, "{pattern}");
        let hidden = sources.iter().filter(|is| **is).count();
        assert_eq!(viewer.shown().len(), 2 - hidden, "{pattern}");
        viewer.run("search.clear", json!({}));
        viewer.settle();
        assert_eq!(viewer.shown(), shown, "{pattern}");
    }
    assert_eq!(viewer.drawings(), jobs);
}

// ---- Another ink, another cell, another text ----

const RGB: Rgb = Rgb {
    r: 0x40,
    g: 0x50,
    b: 0x60,
};

/// While the new pictures are made the old ones are not seen, and their cells
/// are blank: nothing in the text moves.
#[track_caller]
fn assert_changes_ink(viewer: &mut Viewer, ink: Rgb, change: impl FnOnce(&mut Viewer)) {
    let height = usize::from(SIZE.height) - 1;
    let rows = viewer.rows();
    viewer.gate.shut();
    change(viewer);
    assert_eq!(viewer.shown(), [], "the old ones are seen");
    assert_eq!(viewer.rows()[1..height], rows[1..height], "the text moved");
    viewer.gate.open();
    viewer.turn_until(|viewer| !viewer.shown().is_empty());
    assert_as_letters(viewer, SENTENCE, look(SMALL, ink), "the new ones");
    assert_eq!(viewer.rows()[1..height], rows[1..height]);
}

/// That of the class `math.block` for all formulas: a block and a line have
/// the same, whatever the theme has for one in a text.
#[test]
fn another_theme_or_colour_of_the_terminal_makes_them_anew_where_they_are() {
    let mut viewer = Viewer::drawn(SENTENCE, Setup::default());
    assert_as_letters(&mut viewer, SENTENCE, look(SMALL, TOLD), "the premise");
    let theme = |class: &str| {
        let file = format!(
            "base = \"dark\"\n[classes.\"math.block\"]\nfg = \"{class}\"\n\
             [classes.\"math.inline\"]\nfg = \"#ff0000\"\n"
        );
        Theme::from_toml(&file).unwrap()
    };
    assert_changes_ink(&mut viewer, RGB, |viewer| {
        viewer.set_theme(theme("#405060"));
        viewer.run("view.redraw", json!({}));
    });
    assert_changes_ink(&mut viewer, TOLD, |viewer| {
        viewer.set_theme(theme("green"));
        viewer.run("view.redraw", json!({}));
    });
    assert_changes_ink(&mut viewer, LIGHT_GREY, |viewer| {
        viewer.answer(&caps(SMALL), None);
    });
    assert_changes_ink(&mut viewer, DARK_GREY, |viewer| {
        viewer.on(&caps(SMALL), Background::Light, None);
    });
}

#[test]
fn another_size_of_a_cell_makes_them_anew() {
    let mut viewer = Viewer::drawn(SENTENCE, Setup::default());
    for cell in [LARGE, (10, 20), (18, 34), SMALL] {
        viewer.gate.shut();
        viewer.answer(&caps(cell), Some(TOLD));
        assert_eq!(viewer.shown(), [], "the old ones are seen, {cell:?}");
        viewer.gate.open();
        viewer.turn_until(|viewer| !viewer.shown().is_empty());
        assert_as_letters(
            &mut viewer,
            SENTENCE,
            look(cell, TOLD),
            &format!("{cell:?}"),
        );
    }
    let none = Caps {
        cell_size: None,
        ..caps(SMALL)
    };
    viewer.answer(&none, Some(TOLD));
    viewer.settle();
    assert_eq!(viewer.shown(), []);
    assert!(viewer.has_source("$x_1$"));
}

/// What is there is shown at once where it is now; what is new is its source
/// until it is drawn, never the picture that was in its place.
#[test]
fn after_a_reload_each_has_its_own_picture_or_its_source() {
    let mut viewer = Viewer::drawn("so $a^2$ and $b$\n", Setup::default());
    let [a, c] = ["a^2", "c_1"].map(|tex| in_line(tex, look(SMALL, TOLD)));
    let a_at = |x: usize| -> Shown { whole(&a, x as u32, 1) };
    assert_eq!(viewer.shown().len(), 2, "the premise");
    viewer.gate.shut();
    viewer.reload("so $c_1$ and $a^2$\n");
    assert!(viewer.has_source("so $c_1$ and"));
    assert_eq!(viewer.shown(), [a_at("so $c_1$ and ".len())]);
    viewer.gate.open();
    viewer.settle();
    let mut expected = [whole(&c, 3, 1), a_at(3 + usize::from(c.cols) + 5)];
    expected.sort();
    assert_eq!(viewer.shown(), expected);
    assert_eq!(viewer.reader.terminal.transfers(), 3, "a^2 was there");
    viewer.reload("so it is\n");
    assert_eq!(viewer.shown(), []);
}

/// The job that was begun ends after the text is another.
#[test]
fn one_on_its_way_is_never_shown_in_the_new_text() {
    let held = Setup {
        open: false,
        ..Setup::default()
    };
    let mut viewer = Viewer::new("so $a^2$ and $b$\n", held);
    assert!(viewer.is_drawing(), "the premise");
    viewer.reload("so $c_1$ and $b$\n");
    let old = whole(&in_line("a^2", look(SMALL, TOLD)), 0, 0).picture;
    viewer.gate.open();
    viewer.settle_with(|viewer| {
        assert!(viewer.shown().iter().all(|one| one.picture != old));
    });
    assert_as_letters(&mut viewer, "so $c_1$ and $b$\n", look(SMALL, TOLD), "new");
    assert!(!viewer.reader.terminal.has_fingerprint(old), "it was sent");
}
