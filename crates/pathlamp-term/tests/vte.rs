//! VTE terminals (Ptyxis, GNOME Terminal, Tilix): they call themselves
//! a plain xterm, and `VTE_VERSION` or the reply `VTE(version)` to
//! XTVERSION says what they draw. The number is major times 10000,
//! minor times 100 and micro: `8403` is 0.84.3, `5200` is 0.52.0.

use std::time::Instant;

use pathlamp_term::query::{Engine, Query, Reply};
use pathlamp_term::{CapsReport, Overrides, Source, UnderlineStyle, detect};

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

/// The report after the terminal answered XTVERSION with `version`.
fn replied(before: CapsReport, version: &str) -> CapsReport {
    let mut engine = Engine::new(
        before,
        Query::standard(),
        pathlamp_term::query::DEFAULT_TIMEOUT,
    );
    let now = Instant::now();
    assert!(engine.send(now).is_some());
    engine.answer(Reply::Version(version.into()), now);
    engine.report(now)
}

/// `plain`, with what VTE adds to a plain xterm, decided by `source`.
/// Everything else stays: OSC 52, synchronised output, the keyboard and
/// the colour depth among it.
fn with_vte(plain: &CapsReport, source: Source) -> CapsReport {
    let mut vte = plain.clone();
    vte.caps.italic = true;
    vte.caps.strikethrough = true;
    vte.caps.osc8 = true;
    vte.caps.underline = UnderlineStyle::Curly;
    vte.sources.italic = source;
    vte.sources.strikethrough = source;
    vte.sources.osc8 = source;
    vte.sources.underline = source;
    vte
}

#[test]
fn a_vte_version_from_0_52_on_adds_what_vte_draws_to_an_xterm() {
    for term in ["xterm-256color", "xterm", "xterm-direct"] {
        for version in ["5200", "5202", "8403"] {
            let plain = report(&[("TERM", term)]);
            let vte = report(&[("TERM", term), ("VTE_VERSION", version)]);
            assert_eq!(vte, with_vte(&plain, Source::Env), "{term} {version}");
        }
    }
}

#[test]
fn an_override_wins_and_the_other_vte_fields_still_come_from_the_environment() {
    let overrides = Overrides {
        italic: Some(false),
        underline: Some(UnderlineStyle::None),
        ..Overrides::default()
    };
    let r = report_with(
        &[("TERM", "xterm-256color"), ("VTE_VERSION", "8403")],
        &overrides,
    );
    assert_eq!((r.caps.italic, r.sources.italic), (false, Source::Override));
    assert_eq!(
        (r.caps.underline, r.sources.underline),
        (UnderlineStyle::None, Source::Override)
    );
    assert_eq!(
        (r.caps.strikethrough, r.sources.strikethrough),
        (true, Source::Env)
    );
    assert_eq!((r.caps.osc8, r.sources.osc8), (true, Source::Env));
}

#[test]
fn the_reply_vte_says_the_same_where_the_variable_is_missing() {
    for version in ["VTE(5200)", "VTE(8403)"] {
        let plain = report(&[("TERM", "xterm-256color")]);
        let after = replied(plain.clone(), version);
        let expected = with_vte(&plain, Source::Query);
        assert_eq!(after.caps, expected.caps, "{version}");
        assert_eq!(after.sources, expected.sources, "{version}");
    }
}

#[test]
fn an_override_beats_the_vte_reply() {
    let overrides = Overrides {
        osc8: Some(false),
        underline: Some(UnderlineStyle::None),
        ..Overrides::default()
    };
    let r = replied(
        report_with(&[("TERM", "xterm-256color")], &overrides),
        "VTE(8403)",
    );
    assert_eq!((r.caps.osc8, r.sources.osc8), (false, Source::Override));
    assert_eq!(
        (r.caps.underline, r.sources.underline),
        (UnderlineStyle::None, Source::Override)
    );
    assert_eq!((r.caps.italic, r.sources.italic), (true, Source::Query));
    assert_eq!(
        (r.caps.strikethrough, r.sources.strikethrough),
        (true, Source::Query)
    );
}
