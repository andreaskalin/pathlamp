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

/// `plain`, with what VTE from 0.52 on says of a plain xterm, decided by
/// `source`: what it draws, and that it drops OSC 52 (`false` as before,
/// now known). Everything else stays: synchronised output, the keyboard
/// and the colour depth among it.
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
    vte.sources.osc52 = source;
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
fn a_value_that_is_no_number_is_ignored() {
    let plain = report(&[XTERM]);
    for value in [
        "",
        "0",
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
        osc52: Some(false),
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
fn a_reply_that_is_not_vte_changes_nothing() {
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

// OSC 52: VTE reads it and does nothing, so where the VTE rule counts
// `osc52` is false and the source names what told of VTE.

fn osc52(report: &CapsReport) -> (bool, Source) {
    (report.caps.osc52, report.sources.osc52)
}

#[test]
fn the_variable_says_there_is_no_osc_52_in_vte_of_any_version() {
    for term in ["xterm-256color", "xterm", "xterm-direct"] {
        for version in ["3600", "5100", "5199", "5200", "8403"] {
            let r = report(&[("TERM", term), ("VTE_VERSION", version)]);
            assert_eq!(osc52(&r), (false, Source::Env), "{term} {version}");
        }
    }
}

#[test]
fn a_vte_before_0_52_draws_as_a_plain_xterm_and_only_drops_osc_52() {
    let mut expected = report(&[XTERM]);
    expected.sources.osc52 = Source::Env;
    assert_eq!(report(&[XTERM, ("VTE_VERSION", "5100")]), expected);
}

#[test]
fn the_reply_vte_says_there_is_no_osc_52() {
    for version in ["VTE(3600)", "VTE(5199)", "VTE(5200)", "VTE(8403)"] {
        let after = replied(report(&[XTERM]), version);
        assert_eq!(osc52(&after), (false, Source::Query), "{version}");
    }
}

/// DA1 listing 52, for a later VTE that has OSC 52, after `before` and
/// a reply `VTE(8403)`.
fn vte_listing_52(before: CapsReport) -> CapsReport {
    let mut engine = Engine::new(
        before,
        Query::standard(),
        pathlamp_term::query::DEFAULT_TIMEOUT,
    );
    let now = Instant::now();
    assert!(engine.send(now).is_some());
    engine.answer(Reply::Version("VTE(8403)".into()), now);
    engine.answer(Reply::PrimaryAttributes(vec![65, 1, 52]), now);
    engine.report(now)
}

#[test]
fn guard_a_vte_whose_da1_lists_52_has_osc_52() {
    for vars in [&[XTERM][..], &[XTERM, ("VTE_VERSION", "8403")]] {
        let after = vte_listing_52(report(vars));
        assert_eq!(osc52(&after), (true, Source::Query), "{vars:?}");
    }
}

#[test]
fn guard_an_osc_52_override_wins_both_ways_over_the_variable_and_the_replies() {
    for value in [true, false] {
        let overrides = Overrides {
            osc52: Some(value),
            ..Overrides::default()
        };
        let env = report_with(&[XTERM, ("VTE_VERSION", "8403")], &overrides);
        assert_eq!(osc52(&env), (value, Source::Override));
        let by_reply = replied(report_with(&[XTERM], &overrides), "VTE(8403)");
        assert_eq!(osc52(&by_reply), (value, Source::Override));
        let listing = vte_listing_52(env);
        assert_eq!(osc52(&listing), (value, Source::Override));
    }
}

#[test]
fn guard_in_a_multiplexer_or_another_terminal_osc_52_is_as_it_was() {
    let cases: [&[(&str, &str)]; 6] = [
        &[XTERM, ("TMUX", "/nonexistent/tmux,1,0")],
        &[XTERM, ("ZELLIJ", "0")],
        &[XTERM, ("STY", "1.pts-0.host")],
        &[("TERM", "screen-256color"), ("STY", "1.pts-0.host")],
        &[("TERM", "tmux-256color")],
        &[XTERM],
    ];
    for vars in cases {
        let inherited = [vars, &[("VTE_VERSION", "8403")]].concat();
        let r = report(&inherited);
        if vars.len() > 1 || vars[0] != XTERM {
            assert_eq!(osc52(&r), (false, Source::Default), "{vars:?}");
            let after = replied(r, "VTE(8403)");
            assert_eq!(osc52(&after), (false, Source::Default), "{vars:?}");
        }
        assert_eq!(osc52(&report(vars)), (false, Source::Default), "{vars:?}");
    }
    let kitty = report(&[("TERM", "xterm-kitty"), ("VTE_VERSION", "8403")]);
    assert_eq!(osc52(&kitty), (true, Source::Env));
}

// `VTE_VERSION` is inherited by a terminal started from a shell in a
// VTE terminal. Its own reply wins: when that names another terminal,
// the variable says nothing about OSC 52.

/// Replies to XTVERSION that name a terminal that is not VTE.
const NOT_VTE: [&str; 4] = [
    "XTerm(390)",
    "WezTerm 20240203-110809-5046fc22",
    "kitty(0.35.2)",
    "foot(1.16.2)",
];

/// The report after XTVERSION answered `version`, if it did, and DA1
/// listed `attributes`.
fn answered(before: CapsReport, version: Option<&str>, attributes: &[u16]) -> CapsReport {
    let mut engine = Engine::new(
        before,
        Query::standard(),
        pathlamp_term::query::DEFAULT_TIMEOUT,
    );
    let now = Instant::now();
    assert!(engine.send(now).is_some());
    if let Some(version) = version {
        engine.answer(Reply::Version(version.into()), now);
    }
    engine.answer(Reply::PrimaryAttributes(attributes.to_vec()), now);
    engine.report(now)
}

#[test]
fn a_reply_naming_another_terminal_cancels_what_the_variable_said_of_osc_52() {
    for term in ["xterm-256color", "xterm", "xterm-direct"] {
        let without = report(&[("TERM", term)]);
        for variable in ["5100", "8403"] {
            for version in NOT_VTE {
                let vars = [("TERM", term), ("VTE_VERSION", variable)];
                for after in [
                    replied(report(&vars), version),
                    answered(report(&vars), Some(version), &[62]),
                ] {
                    assert_eq!(
                        osc52(&after),
                        osc52(&without),
                        "{term} {variable} {version}"
                    );
                    assert!(!after.vte_drops_osc52(), "{term} {variable} {version}");
                }
            }
        }
    }
}

#[test]
fn guard_the_other_vte_fields_keep_the_variables_word_after_such_a_reply() {
    let before = report(&[XTERM, ("VTE_VERSION", "8403")]);
    for version in NOT_VTE {
        let after = replied(before.clone(), version);
        assert_eq!(
            (
                after.caps.italic,
                after.caps.strikethrough,
                after.caps.osc8,
                after.caps.underline
            ),
            (true, true, true, UnderlineStyle::Curly),
            "{version}"
        );
        assert_eq!(
            (
                after.sources.italic,
                after.sources.strikethrough,
                after.sources.osc8,
                after.sources.underline
            ),
            (Source::Env, Source::Env, Source::Env, Source::Env),
            "{version}"
        );
    }
}

#[test]
fn guard_no_reply_a_malformed_one_and_vtes_own_leave_the_variables_word() {
    let before = report(&[XTERM, ("VTE_VERSION", "8403")]);
    for version in [
        None,
        Some(""),
        Some("VTE"),
        Some("VTE()"),
        Some("VTE(abc)"),
        Some("VTE(0)"),
        Some("VTE( 8403)"),
        Some("VTE(8403"),
        Some("VTE(8403) more"),
        Some("VTE(5100)"),
        Some("VTE(8403)"),
    ] {
        let after = answered(before.clone(), version, &[62]);
        assert_eq!(osc52(&after), (false, Source::Env), "{version:?}");
        assert!(after.vte_drops_osc52(), "{version:?}");
    }
}

#[test]
fn guard_after_such_a_reply_an_override_and_da1_listing_52_still_win() {
    let vars = [XTERM, ("VTE_VERSION", "8403")];
    for version in NOT_VTE {
        let listed = answered(report(&vars), Some(version), &[62, 52]);
        assert_eq!(osc52(&listed), (true, Source::Query), "{version}");
        for value in [true, false] {
            let overrides = Overrides {
                osc52: Some(value),
                ..Overrides::default()
            };
            for attributes in [&[62][..], &[62, 52]] {
                let after = answered(report_with(&vars, &overrides), Some(version), attributes);
                assert_eq!(osc52(&after), (value, Source::Override), "{version}");
            }
        }
    }
}

#[test]
fn guard_such_a_reply_takes_no_osc_52_from_a_terminal_term_names() {
    let vars = [("TERM", "xterm-kitty"), ("VTE_VERSION", "8403")];
    for version in NOT_VTE {
        let after = replied(report(&vars), version);
        assert_eq!(osc52(&after), (true, Source::Env), "{version}");
    }
}
