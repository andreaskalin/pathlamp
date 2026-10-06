//! `sgr::line`: styled runs as text with SGR sequences, degraded to
//! `Caps` on the way.

use codeless_term::{Caps, ColorDepth, UnderlineStyle, degrade, detect, sgr};
use codeless_theme::{Color, Style, Underline};
use proptest::prelude::*;

fn caps(color: ColorDepth) -> Caps {
    let mut caps = detect(&|_| None, &Default::default()).caps;
    caps.color = color;
    caps.italic = true;
    caps.underline = UnderlineStyle::Curly;
    caps.strikethrough = true;
    caps
}

fn fg(color: Color) -> Style {
    Style {
        fg: Some(color),
        ..Style::default()
    }
}

#[test]
fn a_plain_run_is_bare_text() {
    let line = sgr::line(&[("plain", Style::default())], &caps(ColorDepth::Rgb));
    assert_eq!(line, "plain");
}

#[test]
fn a_styled_run_is_one_sequence_the_text_and_a_reset() {
    let heading = Style {
        fg: Some(Color::Cyan),
        bold: true,
        underline: Underline::Single,
        ..Style::default()
    };
    let line = sgr::line(
        &[("# ", Style::default()), ("Title", heading)],
        &caps(ColorDepth::Ansi16),
    );
    assert_eq!(line, "# \x1b[1;4;36mTitle\x1b[0m");
}

#[test]
fn named_colours_use_the_16_colour_codes() {
    let c = caps(ColorDepth::Rgb);
    assert_eq!(
        sgr::line(&[("x", fg(Color::Black))], &c),
        "\x1b[30mx\x1b[0m"
    );
    assert_eq!(
        sgr::line(&[("x", fg(Color::White))], &c),
        "\x1b[37mx\x1b[0m"
    );
    assert_eq!(
        sgr::line(&[("x", fg(Color::BrightBlack))], &c),
        "\x1b[90mx\x1b[0m"
    );
    assert_eq!(
        sgr::line(&[("x", fg(Color::BrightWhite))], &c),
        "\x1b[97mx\x1b[0m"
    );
}

#[test]
fn rgb_is_written_at_the_depth_it_degrades_to() {
    let orange = fg(Color::Rgb(250, 130, 10));
    let at = |depth| sgr::line(&[("x", orange)], &caps(depth));
    assert_eq!(at(ColorDepth::Rgb), "\x1b[38;2;250;130;10mx\x1b[0m");
    assert_eq!(at(ColorDepth::Ansi256), "\x1b[38;5;208mx\x1b[0m");
    assert_eq!(at(ColorDepth::Ansi16), "\x1b[33mx\x1b[0m");
    assert_eq!(at(ColorDepth::None), "x");
}

#[test]
fn without_colour_the_attributes_stay() {
    let style = Style {
        fg: Some(Color::Red),
        bold: true,
        italic: true,
        underline: Underline::Curly,
        strikethrough: true,
        reverse: true,
    };
    let line = sgr::line(&[("x", style)], &caps(ColorDepth::None));
    assert_eq!(line, "\x1b[1;3;4:3;7;9mx\x1b[0m");
}

#[test]
fn control_characters_in_the_text_never_reach_the_output() {
    let line = sgr::line(
        &[("a\x1b[31mb\x07", fg(Color::Red))],
        &caps(ColorDepth::Ansi16),
    );
    assert_eq!(line, "\x1b[31ma\u{fffd}[31mb\u{fffd}\x1b[0m");
}

#[test]
fn strikethrough_without_the_capability_is_tildes() {
    let mut c = caps(ColorDepth::None);
    c.strikethrough = false;
    let struck = Style {
        strikethrough: true,
        ..Style::default()
    };
    assert_eq!(sgr::line(&[("gone", struck)], &c), "~gone~");
}

/// Every escape sequence in `text` is a well-formed SGR sequence
/// (`ESC [`, parameters of digits, `;` and `:`, then `m`); returns the
/// text with them removed, or `None` when one is not.
fn strip_sgr(text: &str) -> Option<String> {
    let mut plain = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            plain.push(c);
            continue;
        }
        if chars.next() != Some('[') {
            return None;
        }
        loop {
            match chars.next()? {
                'm' => break,
                '0'..='9' | ';' | ':' => {}
                _ => return None,
            }
        }
    }
    Some(plain)
}

fn any_color() -> impl Strategy<Value = Option<Color>> {
    prop_oneof![
        Just(None),
        (0u8..16).prop_map(|n| Some(
            degrade(&fg(Color::Indexed(n)), &caps(ColorDepth::Ansi16))
                .style
                .fg
                .expect("a named colour")
        )),
        any::<u8>().prop_map(|n| Some(Color::Indexed(n))),
        (any::<u8>(), any::<u8>(), any::<u8>()).prop_map(|(r, g, b)| Some(Color::Rgb(r, g, b))),
    ]
}

fn any_style() -> impl Strategy<Value = Style> {
    (
        any_color(),
        any::<bool>(),
        any::<bool>(),
        prop_oneof![
            Just(Underline::None),
            Just(Underline::Single),
            Just(Underline::Curly)
        ],
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(fg, bold, italic, underline, strikethrough, reverse)| Style {
                fg,
                bold,
                italic,
                underline,
                strikethrough,
                reverse,
            },
        )
}

fn any_caps() -> impl Strategy<Value = Caps> {
    (
        prop_oneof![
            Just(ColorDepth::None),
            Just(ColorDepth::Ansi16),
            Just(ColorDepth::Ansi256),
            Just(ColorDepth::Rgb)
        ],
        any::<bool>(),
        prop_oneof![
            Just(UnderlineStyle::None),
            Just(UnderlineStyle::Single),
            Just(UnderlineStyle::Curly)
        ],
        any::<bool>(),
    )
        .prop_map(|(color, italic, underline, strikethrough)| {
            let mut c = caps(color);
            c.italic = italic;
            c.underline = underline;
            c.strikethrough = strikethrough;
            c
        })
}

proptest! {
    #[test]
    fn output_is_well_formed_sgr_around_the_plain_text(
        runs in prop::collection::vec(("[a-z \u{1b}\u{7}é字]{0,6}", any_style()), 0..6),
        c in any_caps(),
    ) {
        let borrowed: Vec<(&str, Style)> =
            runs.iter().map(|(text, style)| (text.as_str(), *style)).collect();
        let line = sgr::line(&borrowed, &c);
        let plain = strip_sgr(&line);
        prop_assert!(plain.is_some(), "malformed: {:?}", line);
        let expected: String = runs
            .iter()
            .map(|(text, style)| {
                let text: String = text
                    .chars()
                    .map(|ch| if ch.is_control() { '\u{fffd}' } else { ch })
                    .collect();
                if style.strikethrough && !c.strikethrough {
                    format!("~{text}~")
                } else {
                    text
                }
            })
            .collect();
        prop_assert_eq!(plain.unwrap(), expected);
        // Every sequence that sets a style is closed by a reset.
        prop_assert!(line.matches("\x1b[").count() % 2 == 0, "{:?}", line);
        prop_assert!(line.is_empty() || !line.contains('\x1b') || line.ends_with("\x1b[0m"));
    }
}
