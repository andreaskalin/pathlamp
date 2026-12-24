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

const XTERM: (&str, &str) = ("TERM", "xterm-256color");

#[test]
fn a_value_that_is_no_number_from_5200_on_is_ignored() {
    let plain = report(&[XTERM]);
    for value in [
        "",
        "0",
        "5100",
        "5199",
        "abc",
        "-1",
        "-8403",
        "99999999999999999999999",
        " ",
        " 8403",
        "8403 ",
        "8 403",
        "8403.0",
        "0.84.3",
        "8403abc",
    ] {
        assert_eq!(report(&[XTERM, ("VTE_VERSION", value)]), plain, "{value:?}");
    }
}

#[test]
fn the_variable_counts_only_for_an_xterm_outside_a_multiplexer() {
    let terms = [
        "xterm-kitty",
        "xterm-ghostty",
        "foot",
        "alacritty",
        "wezterm",
        "linux",
        "ansi",
        "vt100",
        "dumb",
        "tmux-256color",
        "screen",
        "screen-256color",
        "rxvt-unicode-256color",
    ];
    let multiplexed = [
        ("TMUX", "/nonexistent/tmux,1,0"),
        ("STY", "1.pts-0.host"),
        ("ZELLIJ", "0"),
    ];
    let mut cases: Vec<Vec<(&str, &str)>> = terms.iter().map(|t| vec![("TERM", *t)]).collect();
    cases.extend(multiplexed.iter().map(|m| vec![XTERM, *m]));
    cases.extend(multiplexed.iter().map(|m| vec![("TERM", "xterm"), *m]));
    cases.push(vec![]);
    for vars in cases {
        let with = [vars.as_slice(), &[("VTE_VERSION", "8403")]].concat();
        assert_eq!(report(&with), report(&vars), "{vars:?}");
    }
}

#[test]
fn an_override_of_every_vte_field_beats_the_variable_and_the_reply() {
    let overrides = Overrides {
        italic: Some(false),
        strikethrough: Some(false),
        osc8: Some(false),
        underline: Some(UnderlineStyle::Single),
        ..Overrides::default()
    };
    let plain = report_with(&[XTERM], &overrides);
    let env = report_with(&[XTERM, ("VTE_VERSION", "8403")], &overrides);
    assert_eq!(env, plain);
    let after = replied(env, "VTE(8403)");
    assert_eq!(after.caps, plain.caps);
    assert_eq!(after.sources, plain.sources);
}

#[test]
fn a_reply_that_is_not_a_new_enough_vte_changes_nothing() {
    let plain = report(&[XTERM]);
    let long_digits = format!("VTE({})", "9".repeat(60_000));
    let long_prefix = format!("{}VTE(8403)", "x".repeat(60_000));
    for version in [
        "",
        "VTE",
        "VTE()",
        "VTE(abc)",
        "VTE(-1)",
        "VTE( 8403)",
        "VTE(5100)",
        "VTE(5199)",
        "XTerm(390)",
        "tmux 3.4",
        "XVTE(8403)",
        "VTEx(8403)",
        "libvte(8403)",
        "VTE2(8403)",
        "other VTE(8403)",
        "other(VTE(8403))",
        "VTE(84\x1b]8;;x\x0703)",
        "VTE\n(8403)",
        "\x1b[31mVTE(8403)",
        &long_digits,
        &long_prefix,
    ] {
        let after = replied(plain.clone(), version);
        let shown: String = version.chars().take(40).collect();
        assert_eq!(after.caps, plain.caps, "{shown:?}");
        assert_eq!(after.sources, plain.sources, "{shown:?}");
    }
}

#[test]
fn the_reply_of_a_truecolor_terminal_adds_nothing_of_vte() {
    let plain = report(&[XTERM]);
    for version in ["kitty(0.35.2)", "WezTerm 20240203", "foot(1.16.2)"] {
        let after = replied(plain.clone(), version);
        assert_eq!(
            (
                after.caps.italic,
                after.caps.strikethrough,
                after.caps.osc8,
                after.caps.underline
            ),
            (false, false, false, UnderlineStyle::Single),
            "{version}"
        );
    }
}
