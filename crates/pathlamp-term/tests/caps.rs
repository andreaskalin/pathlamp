//! Capability detection from the environment: pure, table-driven.

use pathlamp_term::{
    CapsReport, ColorDepth, GlyphSet, KeyboardProtocol, Multiplexer, Overrides, Source,
    UnderlineStyle, Unicode, detect,
};

const CELL: pathlamp_term::CellSize = pathlamp_term::CellSize {
    width: 9,
    height: 20,
};

type Vars<'a> = &'a [(&'a str, &'a str)];

fn report_with(vars: &[(&str, &str)], overrides: &Overrides) -> CapsReport {
    let lookup = |name: &str| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.to_string())
    };
    detect(&lookup, overrides)
}

fn report(vars: &[(&str, &str)]) -> CapsReport {
    report_with(vars, &Overrides::default())
}

#[test]
fn colour_from_the_environment() {
    use ColorDepth::*;
    use Source::{Default as Def, Env};
    let table: &[(Vars, ColorDepth, Source)] = &[
        // AC: the allow-list wins with COLORTERM empty or absent.
        (&[("TERM", "xterm-kitty"), ("COLORTERM", "")], Rgb, Env),
        (&[("TERM", "xterm-kitty")], Rgb, Env),
        (&[("TERM", "xterm-256color")], Ansi256, Env),
        // NO_COLOR beats everything below it.
        (&[("NO_COLOR", "1"), ("TERM", "xterm-kitty")], None, Env),
        (
            &[
                ("NO_COLOR", "1"),
                ("COLORTERM", "truecolor"),
                ("TERM", "xterm-256color"),
            ],
            None,
            Env,
        ),
        // Present but empty is not set (no-color.org).
        (
            &[("NO_COLOR", ""), ("TERM", "xterm-256color")],
            Ansi256,
            Env,
        ),
        (&[("COLORTERM", "truecolor"), ("TERM", "xterm")], Rgb, Env),
        (&[("COLORTERM", "24bit"), ("TERM", "xterm")], Rgb, Env),
        (
            &[("COLORTERM", "yes"), ("TERM", "xterm-256color")],
            Ansi256,
            Env,
        ),
        // The allow-list.
        (&[("TERM", "alacritty")], Rgb, Env),
        (&[("TERM", "wezterm")], Rgb, Env),
        (&[("TERM", "foot")], Rgb, Env),
        (&[("TERM", "foot-extra")], Rgb, Env),
        (&[("TERM", "xterm-ghostty")], Rgb, Env),
        (&[("TERM", "xterm-direct")], Rgb, Env),
        (&[("TERM", "konsole-direct")], Rgb, Env),
        // 16 and mono.
        (&[("TERM", "linux")], Ansi16, Env),
        (&[("TERM", "ansi")], Ansi16, Env),
        (&[("TERM", "vt100")], None, Env),
        (&[("TERM", "vt220")], None, Env),
        (&[("TERM", "dumb")], None, Env),
        // A terminal we know nothing about.
        (&[("TERM", "xterm")], Ansi16, Def),
        (&[], Ansi16, Def),
    ];
    for (vars, color, source) in table {
        let r = report(vars);
        assert_eq!(
            (r.caps.color, r.sources.color),
            (*color, *source),
            "{vars:?}"
        );
    }
}

#[test]
fn a_colour_override_beats_term_and_colorterm() {
    let overrides = Overrides {
        color: Some(ColorDepth::Ansi16),
        ..Overrides::default()
    };
    let r = report_with(
        &[("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")],
        &overrides,
    );
    assert_eq!(r.caps.color, ColorDepth::Ansi16);
    assert_eq!(r.sources.color, Source::Override);
    assert_eq!(r.sources.italic, Source::Env, "other fields keep detecting");
}

#[test]
fn a_colour_override_beats_no_color() {
    let overrides = Overrides {
        color: Some(ColorDepth::Rgb),
        ..Overrides::default()
    };
    let r = report_with(&[("NO_COLOR", "1")], &overrides);
    assert_eq!(r.caps.color, ColorDepth::Rgb);
}

#[test]
fn every_field_is_overridable() {
    let overrides = Overrides {
        color: Some(ColorDepth::None),
        italic: Some(true),
        underline: Some(UnderlineStyle::Curly),
        strikethrough: Some(true),
        mouse: Some(true),
        alternate_screen: Some(true),
        bracketed_paste: Some(true),
        osc52: Some(true),
        osc8: Some(true),
        unicode: Some(Unicode::Utf8),
        keyboard: Some(KeyboardProtocol::Kitty),
        synchronized_output: Some(true),
        multiplexer: Some(Multiplexer::Tmux),
        locale: Some("x".into()),
        glyphs: Some(GlyphSet::Basic),
        background: Some(pathlamp_term::Background::Light),
        title: Some(true),
        images: Some(pathlamp_term::Images::Kitty),
        cell_size: Some(CELL),
    };
    let r = report_with(&[("TERM", "dumb")], &overrides);
    let json = serde_json::to_value(&r.sources).unwrap();
    for (field, source) in json.as_object().unwrap() {
        assert_eq!(source, "override", "{field}");
    }
    assert!(r.caps.italic && r.caps.mouse && r.caps.osc8 && r.caps.synchronized_output);
    assert!(r.caps.title);
    assert_eq!(r.caps.underline, UnderlineStyle::Curly);
    assert_eq!(r.caps.locale, "x");
    assert_eq!(r.caps.images, pathlamp_term::Images::Kitty);
    assert_eq!(r.caps.cell_size, Some(CELL));
}

#[test]
fn dumb_reports_no_colour_and_no_styling() {
    let r = report(&[("TERM", "dumb")]);
    let c = r.caps;
    assert_eq!(c.color, ColorDepth::None);
    assert!(!c.italic && !c.strikethrough);
    assert_eq!(c.underline, UnderlineStyle::None);
    assert!(!c.mouse && !c.alternate_screen && !c.bracketed_paste);
    assert!(!c.osc52 && !c.osc8 && !c.synchronized_output);
    assert_eq!(c.keyboard, KeyboardProtocol::Legacy);
}

#[test]
fn kitty_gets_the_rich_attributes() {
    let c = report(&[("TERM", "xterm-kitty")]).caps;
    assert!(c.italic && c.strikethrough && c.osc8 && c.osc52 && c.synchronized_output);
    assert_eq!(c.underline, UnderlineStyle::Curly);
    assert!(c.mouse && c.alternate_screen && c.bracketed_paste);
}

#[test]
fn a_plain_xterm_is_conservative() {
    let r = report(&[("TERM", "xterm-256color")]);
    let c = r.caps;
    assert!(!c.italic && !c.strikethrough && !c.osc8 && !c.osc52 && !c.synchronized_output);
    assert_eq!(c.underline, UnderlineStyle::Single);
    assert!(c.mouse && c.alternate_screen && c.bracketed_paste);
    assert_eq!(c.keyboard, KeyboardProtocol::Legacy);
    assert_eq!(r.sources.italic, Source::Default);
    assert_eq!(r.sources.mouse, Source::Env);
}

#[test]
fn the_linux_console_has_no_alternate_screen_or_mouse() {
    let c = report(&[("TERM", "linux")]).caps;
    assert!(!c.alternate_screen && !c.mouse);
}

#[test]
fn the_console_class_and_dumb_say_no_to_osc_52_and_osc_8_from_the_environment() {
    for term in ["linux", "ansi", "vt100", "vt220", "dumb"] {
        let r = report(&[("TERM", term)]);
        assert!(!r.caps.osc52 && !r.caps.osc8, "{term}");
        assert_eq!(r.sources.osc52, Source::Env, "{term}");
        assert_eq!(r.sources.osc8, Source::Env, "{term}");
    }
    // An xterm is not known to lack them: OSC 52 may work there with
    // configuration (tmux's `set-clipboard`), so it is a default.
    let xterm = report(&[("TERM", "xterm-256color")]);
    assert!(!xterm.caps.osc52);
    assert_eq!(xterm.sources.osc52, Source::Default);
    assert_eq!(xterm.sources.osc8, Source::Default);
}

#[test]
fn the_console_class_and_dumb_say_no_to_the_xterm_trio_from_the_environment() {
    for term in ["linux", "ansi", "vt100", "vt220", "dumb"] {
        let r = report(&[("TERM", term)]);
        assert_eq!(r.sources.mouse, Source::Env, "{term}");
        assert_eq!(r.sources.alternate_screen, Source::Env, "{term}");
        assert_eq!(r.sources.bracketed_paste, Source::Env, "{term}");
    }
}

#[test]
fn nothing_is_assumed_without_term() {
    let r = report(&[]);
    let c = r.caps;
    assert!(!c.mouse && !c.alternate_screen && !c.bracketed_paste && !c.italic);
    assert_eq!(c.underline, UnderlineStyle::None);
    assert_eq!(r.sources.mouse, Source::Default);
}

#[test]
fn multiplexers_are_noted_and_hold_back_what_they_drop() {
    let tmux = report(&[
        ("TERM", "xterm-kitty"),
        ("TMUX", "/nonexistent/tmux-1000/default,1,0"),
    ]);
    assert_eq!(tmux.caps.multiplexer, Multiplexer::Tmux);
    assert_eq!(tmux.sources.multiplexer, Source::Env);
    assert_eq!(tmux.caps.underline, UnderlineStyle::Single, "needs Smulx");
    assert!(!tmux.caps.osc8 && !tmux.caps.osc52 && !tmux.caps.synchronized_output);
    let zellij = report(&[("TERM", "xterm-kitty"), ("ZELLIJ", "0")]);
    assert_eq!(zellij.caps.multiplexer, Multiplexer::Zellij);
    assert_eq!(zellij.caps.underline, UnderlineStyle::Curly);
    assert!(zellij.caps.osc8 && zellij.caps.osc52);
    let none = report(&[("TERM", "xterm-kitty")]);
    assert_eq!(none.caps.multiplexer, Multiplexer::None);
    assert_eq!(none.sources.multiplexer, Source::Default);
}

#[test]
fn locale_is_lc_all_then_lc_ctype_then_lang() {
    let table: &[(Vars, &str, Unicode, Source)] = &[
        (
            &[
                ("LC_ALL", "C"),
                ("LC_CTYPE", "en_US.UTF-8"),
                ("LANG", "en_US.UTF-8"),
            ],
            "C",
            Unicode::Ascii,
            Source::Env,
        ),
        (
            &[("LC_CTYPE", "sv_SE.utf8"), ("LANG", "C")],
            "sv_SE.utf8",
            Unicode::Utf8,
            Source::Env,
        ),
        (
            &[("LANG", "en_US.UTF-8")],
            "en_US.UTF-8",
            Unicode::Utf8,
            Source::Env,
        ),
        (
            &[("LC_ALL", ""), ("LANG", "de_DE.UTF-8@euro")],
            "de_DE.UTF-8@euro",
            Unicode::Utf8,
            Source::Env,
        ),
        (
            &[("LANG", "en_US.ISO-8859-1")],
            "en_US.ISO-8859-1",
            Unicode::Ascii,
            Source::Env,
        ),
        (&[], "", Unicode::Ascii, Source::Default),
    ];
    for (vars, locale, unicode, source) in table {
        let r = report(vars);
        assert_eq!(r.caps.locale, *locale, "{vars:?}");
        assert_eq!(r.caps.unicode, *unicode, "{vars:?}");
        assert_eq!(r.sources.locale, *source, "{vars:?}");
        assert_eq!(r.sources.unicode, *source, "{vars:?}");
    }
}

#[test]
fn colour_depth_parses_and_serialises_by_the_same_names() {
    for (text, depth) in [
        ("none", ColorDepth::None),
        ("16", ColorDepth::Ansi16),
        ("256", ColorDepth::Ansi256),
        ("rgb", ColorDepth::Rgb),
    ] {
        assert_eq!(text.parse::<ColorDepth>().unwrap(), depth);
        assert_eq!(serde_json::to_value(depth).unwrap(), text);
    }
    assert!("8".parse::<ColorDepth>().is_err());
}

#[test]
fn glyph_set_from_locale_and_term() {
    use GlyphSet::*;
    let table: &[(Vars, GlyphSet, Source)] = &[
        (
            &[("LANG", "C"), ("TERM", "xterm-256color")],
            Ascii,
            Source::Env,
        ),
        (
            &[("LANG", "en_US.UTF-8"), ("TERM", "xterm-256color")],
            Unicode,
            Source::Env,
        ),
        (
            &[("LC_ALL", "C"), ("LANG", "en_US.UTF-8")],
            Ascii,
            Source::Env,
        ),
        (
            &[("LANG", "en_US.UTF-8"), ("TERM", "linux")],
            Ascii,
            Source::Env,
        ),
        (
            &[("LANG", "en_US.UTF-8"), ("TERM", "vt100")],
            Ascii,
            Source::Env,
        ),
        (
            &[("LANG", "en_US.UTF-8"), ("TERM", "vt220")],
            Ascii,
            Source::Env,
        ),
        (
            &[("LANG", "en_US.UTF-8"), ("TERM", "dumb")],
            Ascii,
            Source::Env,
        ),
        (&[("LANG", "en_US.UTF-8")], Unicode, Source::Env),
        (&[("TERM", "linux")], Ascii, Source::Env),
        (&[("TERM", "xterm-256color")], Ascii, Source::Default),
        (&[], Ascii, Source::Default),
    ];
    for (vars, glyphs, source) in table {
        let r = report(vars);
        assert_eq!(r.caps.glyphs, *glyphs, "{vars:?}");
        assert_eq!(r.sources.glyphs, *source, "{vars:?}");
    }
}

#[test]
fn a_glyph_override_beats_locale_and_term() {
    let overrides = Overrides {
        glyphs: Some(GlyphSet::Basic),
        ..Overrides::default()
    };
    let r = report_with(&[("LANG", "C"), ("TERM", "linux")], &overrides);
    assert_eq!(r.caps.glyphs, GlyphSet::Basic);
    assert_eq!(r.sources.glyphs, Source::Override);
}

#[test]
fn glyph_sets_parse_by_name() {
    assert_eq!("basic".parse::<GlyphSet>(), Ok(GlyphSet::Basic));
    assert!("fancy".parse::<GlyphSet>().is_err());
}

#[test]
fn color_modes_parse_from_the_flag_values() {
    use pathlamp_term::ColorMode;
    for (text, mode) in [
        ("auto", ColorMode::Auto),
        ("always", ColorMode::Always),
        ("never", ColorMode::Never),
        ("none", ColorMode::Depth(ColorDepth::None)),
        ("16", ColorMode::Depth(ColorDepth::Ansi16)),
        ("256", ColorMode::Depth(ColorDepth::Ansi256)),
        ("rgb", ColorMode::Depth(ColorDepth::Rgb)),
    ] {
        assert_eq!(text.parse::<ColorMode>(), Ok(mode), "{text}");
    }
    let error = "8".parse::<ColorMode>().unwrap_err();
    assert!(error.contains("auto, always, never"), "{error}");
}

#[test]
fn a_depth_and_never_override_the_depth_auto_and_always_do_not() {
    use pathlamp_term::ColorMode;
    assert_eq!(ColorMode::Auto.depth_override(), None);
    assert_eq!(ColorMode::Always.depth_override(), None);
    assert_eq!(ColorMode::Never.depth_override(), Some(ColorDepth::None));
    for depth in [
        ColorDepth::None,
        ColorDepth::Ansi16,
        ColorDepth::Ansi256,
        ColorDepth::Rgb,
    ] {
        assert_eq!(ColorMode::Depth(depth).depth_override(), Some(depth));
    }
    // The override shows in the report as before.
    let overrides = Overrides {
        color: ColorMode::Depth(ColorDepth::Ansi16).depth_override(),
        ..Overrides::default()
    };
    let r = report_with(&[("TERM", "xterm-kitty")], &overrides);
    assert_eq!(r.caps.color, ColorDepth::Ansi16);
    assert_eq!(r.sources.color, Source::Override);
}

#[test]
fn output_depth_by_mode_detected_depth_and_terminal() {
    use ColorDepth::*;
    use pathlamp_term::ColorMode::{self, *};
    let table: &[(ColorMode, ColorDepth, bool, Option<ColorDepth>)] = &[
        // auto: the detected depth on a terminal, nothing when piped.
        (Auto, Rgb, true, Some(Rgb)),
        (Auto, None, true, Some(None)),
        (Auto, Rgb, false, Option::None),
        (Auto, None, false, Option::None),
        // always: the detected depth, at least 16, piped or not.
        (Always, Rgb, false, Some(Rgb)),
        (Always, Ansi256, false, Some(Ansi256)),
        (Always, Ansi16, true, Some(Ansi16)),
        (Always, None, false, Some(Ansi16)),
        // never: nothing.
        (Never, Rgb, true, Option::None),
        (Never, None, false, Option::None),
        // a depth: that depth, piped or not.
        (Depth(Ansi256), Ansi256, false, Some(Ansi256)),
        (Depth(Ansi16), Ansi16, true, Some(Ansi16)),
        (Depth(None), None, false, Some(None)),
        (Depth(Rgb), Rgb, false, Some(Rgb)),
    ];
    for &(mode, detected, terminal, expected) in table {
        assert_eq!(
            mode.output_depth(detected, terminal),
            expected,
            "{mode:?} {detected:?} terminal={terminal}"
        );
    }
}

#[test]
fn xterm_like_and_modern_terminals_and_the_multiplexers_claim_the_title() {
    let table: &[Vars] = &[
        &[("TERM", "xterm")],
        &[("TERM", "xterm-256color")],
        &[("TERM", "xterm-kitty")],
        &[("TERM", "alacritty")],
        &[("TERM", "foot")],
        &[("TERM", "tmux-256color")],
        &[("TERM", "screen-256color")],
        &[("TERM", "xterm-kitty"), ("TMUX", "/nonexistent/tmux,1,0")],
        &[("TERM", "xterm-256color"), ("ZELLIJ", "0")],
    ];
    for vars in table {
        let r = report(vars);
        assert!(r.caps.title, "{vars:?}");
        assert_eq!(r.sources.title, Source::Env, "{vars:?}");
    }
}

#[test]
fn the_console_class_and_dumb_have_no_title_and_nothing_is_assumed_without_term() {
    for term in ["linux", "ansi", "vt100", "vt220", "dumb"] {
        let r = report(&[("TERM", term)]);
        assert!(!r.caps.title, "{term}");
        assert_eq!(r.sources.title, Source::Env, "{term}");
    }
    let r = report(&[]);
    assert!(!r.caps.title);
    assert_eq!(r.sources.title, Source::Default);
    // The control: an xterm claims it.
    assert!(report(&[("TERM", "xterm-256color")]).caps.title);
}

#[test]
fn a_title_override_beats_term() {
    let r = report_with(
        &[("TERM", "xterm-256color")],
        &Overrides {
            title: Some(false),
            ..Overrides::default()
        },
    );
    assert!(!r.caps.title);
    assert_eq!(r.sources.title, Source::Override);
    let r = report_with(
        &[("TERM", "vt100")],
        &Overrides {
            title: Some(true),
            ..Overrides::default()
        },
    );
    assert!(r.caps.title);
    assert_eq!(r.sources.title, Source::Override);
}
