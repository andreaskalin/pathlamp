//! What the terminal can do where the platform says that there is a
//! console that processes virtual terminal sequences: a Windows console,
//! which sets neither `TERM` nor `LANG`. The fact comes in as a fact, so
//! this is tested on every system.
//!
//! What Windows Terminal (`WT_SESSION`) adds, and since which of its
//! versions it draws it: strikethrough 1.3, hyperlinks (OSC 8) 1.4,
//! italics 1.6. `WT_SESSION` does not tell a version, so what came late
//! is not claimed (curly underlines, 1.19), and what a reply settles is
//! left to the reply (OSC 52 in DA1, synchronised output in DECRPM).

use std::time::Instant;

use pathlamp_term::query::{DEFAULT_TIMEOUT, Engine, Query, Reply, asks_on};
use pathlamp_term::{
    CapsReport, ColorDepth, GlyphSet, KeyboardProtocol, Multiplexer, Overrides, Source,
    UnderlineStyle, Unicode, detect_on,
};

fn report_with(vars: &[(&str, &str)], overrides: &Overrides, console: bool) -> CapsReport {
    let lookup = |name: &str| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.to_string())
    };
    detect_on(&lookup, overrides, console)
}

/// The report with a console.
fn console(vars: &[(&str, &str)]) -> CapsReport {
    report_with(vars, &Overrides::default(), true)
}

const WT: (&str, &str) = ("WT_SESSION", "0a1b2c3d-0000-4000-8000-000000000000");

#[test]
fn a_console_without_term_has_colour_mouse_frames_title_and_unicode() {
    let report = console(&[]);
    let (caps, sources) = (&report.caps, &report.sources);
    assert_eq!((caps.color, sources.color), (ColorDepth::Rgb, Source::Env));
    assert_eq!((caps.mouse, sources.mouse), (true, Source::Env));
    assert_eq!(
        (caps.alternate_screen, sources.alternate_screen),
        (true, Source::Env)
    );
    assert_eq!(
        (caps.bracketed_paste, sources.bracketed_paste),
        (true, Source::Env)
    );
    assert_eq!((caps.title, sources.title), (true, Source::Env));
    assert_eq!(
        (caps.underline, sources.underline),
        (UnderlineStyle::Single, Source::Env)
    );
    assert_eq!(
        (caps.glyphs, sources.glyphs),
        (GlyphSet::Unicode, Source::Env)
    );
    assert_eq!(
        (caps.unicode, sources.unicode),
        (Unicode::Utf8, Source::Env)
    );
}

/// Without `WT_SESSION` it may be any console host, and Windows Terminal
/// as the default terminal is such a one too: nothing more is claimed.
#[test]
fn a_console_alone_claims_no_more() {
    let report = console(&[]);
    let (caps, sources) = (&report.caps, &report.sources);
    for (name, value, source) in [
        ("italic", caps.italic, sources.italic),
        ("strikethrough", caps.strikethrough, sources.strikethrough),
        ("osc8", caps.osc8, sources.osc8),
        ("osc52", caps.osc52, sources.osc52),
        (
            "synchronized_output",
            caps.synchronized_output,
            sources.synchronized_output,
        ),
    ] {
        assert_eq!((value, source), (false, Source::Default), "{name}");
    }
    // The console is there all the same.
    assert!(caps.mouse);
    assert_eq!(
        (caps.keyboard, sources.keyboard),
        (KeyboardProtocol::Legacy, Source::Default)
    );
    assert_eq!(
        (caps.multiplexer, sources.multiplexer),
        (Multiplexer::None, Source::Default)
    );
    assert_eq!(
        (caps.locale.as_str(), sources.locale),
        ("", Source::Default)
    );
}

#[test]
fn an_empty_term_counts_as_unset() {
    assert_eq!(console(&[("TERM", "")]), console(&[]));
    assert!(console(&[("TERM", "")]).caps.mouse);
}

#[test]
fn windows_terminal_adds_italics_strikethrough_and_hyperlinks() {
    let plain = console(&[]);
    let mut expected = plain.clone();
    expected.caps.italic = true;
    expected.caps.strikethrough = true;
    expected.caps.osc8 = true;
    expected.sources.italic = Source::Env;
    expected.sources.strikethrough = Source::Env;
    expected.sources.osc8 = Source::Env;
    let report = console(&[WT]);
    assert_eq!(report, expected);
    assert!(report.caps.mouse, "and what every console has");
    assert_eq!(report.caps.underline, UnderlineStyle::Single);
}

#[test]
fn no_color_takes_the_colour_and_nothing_else() {
    let mut expected = console(&[WT]);
    expected.caps.color = ColorDepth::None;
    assert_eq!(console(&[WT, ("NO_COLOR", "1")]), expected);
    assert!(expected.caps.mouse);
}

#[test]
fn overrides_beat_what_the_console_says() {
    let overrides = Overrides {
        color: Some(ColorDepth::Ansi16),
        mouse: Some(false),
        italic: Some(false),
        glyphs: Some(GlyphSet::Ascii),
        ..Overrides::default()
    };
    let report = report_with(&[WT], &overrides, true);
    let (caps, sources) = (&report.caps, &report.sources);
    assert_eq!(
        (caps.color, sources.color),
        (ColorDepth::Ansi16, Source::Override)
    );
    assert_eq!((caps.mouse, sources.mouse), (false, Source::Override));
    assert_eq!((caps.italic, sources.italic), (false, Source::Override));
    assert_eq!(
        (caps.glyphs, sources.glyphs),
        (GlyphSet::Ascii, Source::Override)
    );
    assert_eq!(
        (caps.alternate_screen, sources.alternate_screen),
        (true, Source::Env)
    );
}

/// The replies upgrade a console's capabilities as any terminal's: DA1
/// listing 52 (Windows Terminal from 1.22 on, while its setting allows
/// the write) and DECRPM for mode 2026 (from 1.23).
#[test]
fn the_replies_add_the_clipboard_and_synchronised_output() {
    let before = console(&[]);
    assert!(before.caps.alternate_screen);
    assert!(!before.caps.osc52 && !before.caps.synchronized_output);
    let mut engine = Engine::new(before, Query::standard(), DEFAULT_TIMEOUT);
    let now = Instant::now();
    assert!(engine.send(now).is_some());
    engine.answer(
        Reply::Mode {
            mode: 2026,
            setting: 2,
        },
        now,
    );
    engine.answer(Reply::PrimaryAttributes(vec![61, 4, 22, 52]), now);
    let after = engine.report(now);
    assert_eq!(
        (after.caps.osc52, after.sources.osc52),
        (true, Source::Query)
    );
    assert_eq!(
        (
            after.caps.synchronized_output,
            after.sources.synchronized_output
        ),
        (true, Source::Query)
    );
}

#[test]
fn a_console_without_term_is_asked() {
    assert!(asks_on(None, true));
}
