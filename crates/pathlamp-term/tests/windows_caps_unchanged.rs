//! What a console that processes virtual terminal sequences does not
//! change: everything where there is none (Linux, macOS, WSL), and
//! everything where the reader has set `TERM`.

use pathlamp_term::query::{asks, asks_on};
use pathlamp_term::{CapsReport, GlyphSet, Overrides, Source, detect, detect_on};

fn on(vars: &[(&str, &str)], console: Option<bool>) -> CapsReport {
    let lookup = |name: &str| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.to_string())
    };
    match console {
        Some(console) => detect_on(&lookup, &Overrides::default(), console),
        None => detect(&lookup, &Overrides::default()),
    }
}

const WT: (&str, &str) = ("WT_SESSION", "0a1b2c3d-0000-4000-8000-000000000000");

#[test]
fn without_a_console_nothing_changes() {
    let environments: &[&[(&str, &str)]] = &[
        &[],
        &[WT],
        &[("LANG", "en_US.UTF-8")],
        // WSL in Windows Terminal, which passes `WT_SESSION` on.
        &[
            ("TERM", "xterm-256color"),
            ("LANG", "C.UTF-8"),
            ("WSL_DISTRO_NAME", "Ubuntu"),
            WT,
        ],
        &[("WSL_DISTRO_NAME", "Ubuntu"), WT],
        // macOS.
        &[
            ("TERM", "xterm-256color"),
            ("TERM_PROGRAM", "Apple_Terminal"),
            ("LC_CTYPE", "UTF-8"),
        ],
    ];
    for vars in environments {
        assert_eq!(on(vars, Some(false)), on(vars, None), "{vars:?}");
    }
}

/// `WT_SESSION` on a Unix says nothing: it leaks there.
#[test]
fn windows_terminal_s_variable_alone_changes_nothing() {
    assert_eq!(on(&[WT], None), on(&[], None));
    let report = on(&[WT], Some(false));
    assert_eq!(
        (report.caps.italic, report.sources.italic),
        (false, Source::Default)
    );
}

#[test]
fn a_term_the_reader_set_is_as_everywhere() {
    for term in ["dumb", "linux", "vt100", "xterm-256color", "xterm-kitty"] {
        for vars in [
            &[("TERM", term)][..],
            &[("TERM", term), WT],
            &[("TERM", term), ("LANG", "C.UTF-8"), WT],
        ] {
            assert_eq!(on(vars, Some(true)), on(vars, None), "{vars:?}");
        }
        assert_eq!(asks_on(Some(term), true), asks(Some(term)), "{term}");
    }
}

#[test]
fn a_locale_the_reader_set_still_decides_the_glyphs() {
    let report = on(&[("LANG", "C")], Some(true));
    assert_eq!(
        (report.caps.glyphs, report.sources.glyphs),
        (GlyphSet::Ascii, Source::Env)
    );
}

#[test]
fn without_term_or_a_console_nothing_is_asked() {
    assert!(!asks_on(None, false));
}
