//! Frame output: the one way a client draws. Every frame is bracketed
//! by synchronised output when `Caps` says the terminal supports it,
//! styles are degraded to `Caps`, and text can never carry a control
//! character to the terminal.

use codeless_term::frame::{self, Frame};
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_theme::{Color, Style};
use proptest::prelude::*;

const BEGIN: &str = "\x1b[?2026h";
const END: &str = "\x1b[?2026l";

fn caps(overrides: Overrides) -> Caps {
    detect(&|_| None, &overrides).caps
}

fn synchronised() -> Caps {
    caps(Overrides {
        synchronized_output: Some(true),
        ..Overrides::default()
    })
}

fn unsynchronised() -> Caps {
    caps(Overrides {
        synchronized_output: Some(false),
        ..Overrides::default()
    })
}

/// The bytes one frame writes.
fn bytes(caps: &Caps, paint: impl FnOnce(&mut Frame<'_>) -> std::io::Result<()>) -> String {
    let mut out = Vec::new();
    frame::draw(&mut out, caps, paint).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn a_frame_is_bracketed_by_synchronised_output_when_caps_support_it() {
    let out = bytes(&synchronised(), |f| f.put(0, 0, "hello", &Style::default()));
    assert!(out.starts_with(BEGIN), "{out:?}");
    assert!(out.ends_with(END), "{out:?}");
    assert_eq!(out.matches(BEGIN).count(), 1);
    assert_eq!(out.matches(END).count(), 1);
}

#[test]
fn a_frame_has_no_synchronised_output_when_caps_lack_it() {
    let out = bytes(&unsynchronised(), |f| {
        f.put(0, 0, "hello", &Style::default())
    });
    assert!(out.contains("hello"), "{out:?}");
    assert!(!out.contains("2026"), "{out:?}");
}

#[test]
fn an_empty_frame_is_still_bracketed() {
    let out = bytes(&synchronised(), |_| Ok(()));
    assert!(out.starts_with(BEGIN) && out.ends_with(END), "{out:?}");
}

#[test]
fn put_moves_to_the_cell_before_writing() {
    let out = bytes(&unsynchronised(), |f| f.put(4, 2, "x", &Style::default()));
    // Cursor positions are one-based: row 3, column 5.
    let at = out.find("\x1b[3;5H").expect("a cursor move");
    assert!(out[at..].contains('x'), "{out:?}");
}

#[test]
fn clear_erases_the_whole_screen() {
    let out = bytes(&unsynchronised(), |f| f.clear());
    assert!(out.contains("\x1b[2J"), "{out:?}");
}

#[test]
fn put_replaces_control_characters_in_the_text() {
    let out = bytes(&unsynchronised(), |f| {
        f.put(0, 0, "a\x1b[31mb\x07c\r\n", &Style::default())
    });
    assert!(!out.contains("\x1b[31m"), "{out:?}");
    assert!(!out.contains('\x07'), "{out:?}");
    assert!(!out.contains('\r') && !out.contains('\n'), "{out:?}");
    assert!(out.contains("a\u{fffd}[31mb\u{fffd}c"), "{out:?}");
}

#[test]
fn put_degrades_the_style_to_the_caps() {
    let caps = caps(Overrides {
        color: Some(ColorDepth::Ansi16),
        synchronized_output: Some(false),
        ..Overrides::default()
    });
    let style = Style {
        fg: Some(Color::Rgb(250, 130, 10)),
        ..Style::default()
    };
    let out = bytes(&caps, |f| f.put(0, 0, "x", &style));
    // #fa820a degrades to yellow at 16 colours (see `degrade`).
    assert!(out.contains("\x1b[38;5;3m"), "{out:?}");
    assert!(!out.contains("38;2;"), "{out:?}");
}

#[test]
fn put_draws_the_tilde_decoration_when_strikethrough_is_missing() {
    let caps = caps(Overrides {
        strikethrough: Some(false),
        underline: Some(UnderlineStyle::Single),
        ..Overrides::default()
    });
    let style = Style {
        strikethrough: true,
        ..Style::default()
    };
    let out = bytes(&caps, |f| f.put(0, 0, "gone", &style));
    assert!(out.contains("~gone~"), "{out:?}");
}

#[test]
fn a_frame_ends_with_attributes_reset() {
    let style = Style {
        bold: true,
        ..Style::default()
    };
    let out = bytes(&unsynchronised(), |f| f.put(0, 0, "b", &style));
    assert!(out.ends_with("\x1b[0m"), "{out:?}");
}

#[test]
fn the_terminal_is_not_drawn_on_when_not_entered() {
    let drawn = frame::draw_terminal(&synchronised(), |_| panic!("not called")).unwrap();
    assert!(!drawn);
}

proptest! {
    /// Whatever the text, the escape sequences a `put` writes are its
    /// own: the text adds none.
    #[test]
    fn text_never_adds_an_escape(text in "[\\x00-\\x1f\\x7f\\u{80}-\\u{9f}a-z\\[;]{0,40}") {
        let caps = unsynchronised();
        let plain = bytes(&caps, |f| f.put(1, 1, "", &Style::default()));
        let out = bytes(&caps, |f| f.put(1, 1, &text, &Style::default()));
        prop_assert_eq!(out.matches('\x1b').count(), plain.matches('\x1b').count());
        prop_assert!(!out.chars().any(|c| c.is_control() && c != '\x1b'));
    }
}

#[test]
fn put_draws_reverse_at_every_colour_depth() {
    let style = Style {
        reverse: true,
        ..Style::default()
    };
    for depth in [ColorDepth::None, ColorDepth::Ansi16, ColorDepth::Rgb] {
        let caps = caps(Overrides {
            color: Some(depth),
            synchronized_output: Some(false),
            ..Overrides::default()
        });
        let out = bytes(&caps, |f| f.put(0, 0, "x", &style));
        assert!(out.contains("\x1b[7m"), "{depth:?}: {out:?}");
    }
}
