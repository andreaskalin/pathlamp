//! The query engine: one batch fenced by DA1, replies matched by
//! content, a deadline after which nothing more is taken. Pure: the
//! time is passed in.

use std::time::{Duration, Instant};

use pathlamp_term::query::{self, ColorSlot, Engine, Query, QueryState, Reply, Rgb};
use pathlamp_term::{Background, CapsReport, Overrides, Source, detect};

const TIMEOUT: Duration = Duration::from_millis(1000);

fn env(vars: &[(&str, &str)], overrides: &Overrides) -> CapsReport {
    let lookup = |name: &str| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.to_string())
    };
    detect(&lookup, overrides)
}

fn xterm() -> CapsReport {
    env(&[("TERM", "xterm-256color")], &Overrides::default())
}

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

/// An engine for `report` with the standard queries, sent at the
/// returned instant.
fn sent(report: CapsReport, queries: Vec<Query>) -> (Engine, Instant) {
    let mut engine = Engine::new(report, queries, TIMEOUT);
    let start = Instant::now();
    assert!(engine.send(start).is_some());
    (engine, start)
}

#[test]
fn the_batch_is_every_query_at_once_with_da1_last_as_the_fence() {
    let mut engine = Engine::new(xterm(), Query::standard(), TIMEOUT);
    let start = Instant::now();
    assert_eq!(engine.report(start).query.state, QueryState::Pending);
    // The queries about pictures are pictures.rs's subject.
    let batch = String::from_utf8(engine.send(start).unwrap()).unwrap();
    let first = "\x1b[>c\x1b[>0q\x1b[?u\x1b[?2026$p\x1b]11;?\x1b\\\x1b]10;?\x1b\\";
    assert!(batch.starts_with(first), "{batch:?}");
    assert!(batch.ends_with("\x1b[c"), "{batch:?}");
    assert_eq!(batch.matches("\x1b[c").count(), 1, "{batch:?}");
    assert_eq!(engine.send(after(start, 5)), None, "sent once");
}

#[test]
fn the_reply_to_da1_upgrades_the_caps_at_once() {
    let env = xterm();
    assert!(!env.caps.osc52);
    let (mut engine, start) = sent(env, Query::standard());
    assert!(engine.answer(Reply::PrimaryAttributes(vec![62, 22, 52]), after(start, 10)));
    // The colour queries are not fenced: still open until answered.
    assert_eq!(
        engine.report(after(start, 10)).query.state,
        QueryState::Pending
    );
    engine.answer(background_reply(BLACKISH), after(start, 12));
    engine.answer(foreground_reply(WHITISH), after(start, 12));
    let report = engine.report(after(start, 12));
    assert!(report.caps.osc52);
    assert_eq!(report.sources.osc52, Source::Query);
    assert_eq!(report.query.state, QueryState::Answered);
    assert_eq!(report.query.primary_attributes, Some(vec![62, 22, 52]));
    assert_eq!(engine.deadline(after(start, 12)), None);
}

#[test]
fn with_no_reply_the_caps_stay_as_the_environment_made_them() {
    let env = xterm();
    let (engine, start) = sent(env.clone(), Query::standard());
    assert_eq!(engine.deadline(after(start, 999)), Some(after(start, 1000)));
    let report = engine.report(after(start, 1000));
    assert_eq!(report.query.state, QueryState::TimedOut);
    assert_eq!(report.caps, env.caps);
    assert_eq!(report.sources, env.sources);
    assert_eq!(engine.deadline(after(start, 1000)), None);
}

#[test]
fn a_reply_after_the_deadline_is_discarded() {
    let (mut engine, start) = sent(xterm(), Query::standard());
    assert!(!engine.answer(Reply::PrimaryAttributes(vec![62, 52]), after(start, 1001)));
    let report = engine.report(after(start, 1001));
    assert!(!report.caps.osc52);
    assert_eq!(report.query.primary_attributes, None);
    assert_eq!(report.query.state, QueryState::TimedOut);
}

#[test]
fn a_reply_before_the_batch_is_sent_is_discarded() {
    let mut engine = Engine::new(xterm(), Query::standard(), TIMEOUT);
    let now = Instant::now();
    assert!(!engine.answer(Reply::PrimaryAttributes(vec![62, 52]), now));
    assert!(!engine.report(now).caps.osc52);
}

#[test]
fn replies_are_matched_by_content_in_any_order_until_the_fence() {
    let (mut engine, start) = sent(xterm(), Query::standard());
    let now = after(start, 30);
    engine.answer(
        Reply::Mode {
            mode: 2026,
            setting: 2,
        },
        now,
    );
    engine.answer(Reply::Version("kitty(0.35.2)".into()), now);
    engine.answer(Reply::KittyKeyboard(0), now);
    engine.answer(Reply::SecondaryAttributes(vec![1, 4000, 29]), now);
    engine.answer(Reply::PrimaryAttributes(vec![62]), now);
    // After the fence nothing more is taken.
    engine.answer(Reply::Version("other".into()), now);
    let report = engine.report(now);
    assert_eq!(report.query.version.as_deref(), Some("kitty(0.35.2)"));
    assert_eq!(report.query.kitty_keyboard, Some(0));
    assert_eq!(report.query.secondary_attributes, Some(vec![1, 4000, 29]));
    assert_eq!(report.query.modes.get(&2026), Some(&2));
    assert!(report.caps.synchronized_output);
    assert_eq!(report.sources.synchronized_output, Source::Query);
}

#[test]
fn a_reply_to_something_not_asked_is_discarded() {
    let (mut engine, start) = sent(xterm(), Query::standard());
    let now = after(start, 5);
    let black = Rgb { r: 0, g: 0, b: 0 };
    assert!(!engine.answer(
        Reply::Color {
            slot: ColorSlot::Palette(4),
            rgb: black
        },
        now
    ));
    assert!(!engine.answer(
        Reply::Mode {
            mode: 2004,
            setting: 1
        },
        now
    ));
    let report = engine.report(now);
    assert!(report.query.palette.is_empty());
    assert!(report.query.modes.is_empty());
}

#[test]
fn colour_queries_outlive_the_fence_until_answered_or_the_deadline() {
    // Through zellij DA1 is answered locally and colour queries go to
    // the host and back: they arrive after the fence.
    let queries = vec![
        Query::Color(ColorSlot::Foreground),
        Query::Color(ColorSlot::Background),
    ];
    let (mut engine, start) = sent(xterm(), queries);
    engine.answer(Reply::PrimaryAttributes(vec![62, 52]), after(start, 5));
    assert_eq!(
        engine.report(after(start, 5)).query.state,
        QueryState::Pending
    );
    assert_eq!(engine.deadline(after(start, 5)), Some(after(start, 1000)));
    let grey = Rgb {
        r: 30,
        g: 30,
        b: 46,
    };
    engine.answer(
        Reply::Color {
            slot: ColorSlot::Background,
            rgb: grey,
        },
        after(start, 40),
    );
    let report = engine.report(after(start, 40));
    assert_eq!(report.query.background, Some(grey));
    assert_eq!(
        report.query.state,
        QueryState::Pending,
        "foreground is still out"
    );
    assert_eq!(
        engine.report(after(start, 1000)).query.state,
        QueryState::TimedOut
    );
}

#[test]
fn synchronised_output_follows_the_mode_report() {
    let tmux = env(
        &[
            ("TERM", "xterm-kitty"),
            ("TMUX", "/nonexistent/tmux-1/default,1,0"),
        ],
        &Overrides::default(),
    );
    assert!(!tmux.caps.synchronized_output);
    let (mut engine, start) = sent(tmux, Query::standard());
    assert!(engine.answer(
        Reply::Mode {
            mode: 2026,
            setting: 1
        },
        after(start, 1)
    ));
    assert!(engine.report(after(start, 1)).caps.synchronized_output);

    let kitty = env(&[("TERM", "xterm-kitty")], &Overrides::default());
    assert!(kitty.caps.synchronized_output);
    let (mut engine, start) = sent(kitty, Query::standard());
    assert!(engine.answer(
        Reply::Mode {
            mode: 2026,
            setting: 0
        },
        after(start, 1)
    ));
    let report = engine.report(after(start, 1));
    assert!(!report.caps.synchronized_output);
    assert_eq!(report.sources.synchronized_output, Source::Query);
}

#[test]
fn an_override_beats_any_reply() {
    let overrides = Overrides {
        osc52: Some(false),
        ..Overrides::default()
    };
    let (mut engine, start) = sent(
        env(&[("TERM", "xterm-256color")], &overrides),
        Query::standard(),
    );
    assert!(!engine.answer(Reply::PrimaryAttributes(vec![62, 52]), after(start, 1)));
    let report = engine.report(after(start, 1));
    assert!(!report.caps.osc52);
    assert_eq!(report.sources.osc52, Source::Override);
}

#[test]
fn skipped_sends_nothing_and_keeps_the_environment() {
    let env = xterm();
    let mut engine = Engine::skipped(env.clone());
    let now = Instant::now();
    assert_eq!(engine.send(now), None);
    assert!(!engine.answer(Reply::PrimaryAttributes(vec![62, 52]), now));
    let report = engine.report(now);
    assert_eq!(report.query.state, QueryState::Skipped);
    assert_eq!(report.caps, env.caps);
    assert_eq!(engine.deadline(now), None);
}

#[test]
fn without_a_terminal_nothing_is_asked() {
    assert_eq!(xterm().query.state, QueryState::None);
}

#[test]
fn consoles_and_dumb_terminals_are_not_asked() {
    // The Linux console prints what it does not understand (the `p` of
    // DECRQM), and nothing a reply could upgrade applies to these.
    for term in ["linux", "vt100", "vt220", "vt52", "ansi", "dumb"] {
        assert!(!query::asks(Some(term)), "{term}");
    }
    assert!(!query::asks(None), "TERM unset: nothing is known");
    for term in [
        "xterm-256color",
        "xterm-kitty",
        "screen",
        "tmux-256color",
        "foot",
    ] {
        assert!(query::asks(Some(term)), "{term}");
    }
}

fn color_after_version(
    vars: &[(&str, &str)],
    overrides: &Overrides,
    version: Option<&str>,
) -> (pathlamp_term::ColorDepth, Source) {
    let (mut engine, start) = sent(env(vars, overrides), Query::standard());
    let now = after(start, 20);
    if let Some(version) = version {
        engine.answer(Reply::Version(version.into()), now);
    }
    engine.answer(Reply::PrimaryAttributes(vec![62]), now);
    let report = engine.report(now);
    (report.caps.color, report.sources.color)
}

#[test]
fn the_eight_step_colour_order_against_env_and_query_pairs() {
    use pathlamp_term::ColorDepth::{Ansi16, Ansi256, Rgb};
    use pathlamp_term::Source::{Default, Env, Override, Query as Queried};
    let no_colour = pathlamp_term::ColorDepth::None;
    let over = Overrides::default();
    let forced = Overrides {
        color: Some(Ansi16),
        ..Overrides::default()
    };
    type Row<'a> = (
        &'a [(&'a str, &'a str)],
        &'a Overrides,
        Option<&'a str>,
        pathlamp_term::ColorDepth,
        Source,
    );
    let table: &[Row] = &[
        // 1. override beats everything, queries included.
        (
            &[("TERM", "xterm-256color")],
            &forced,
            Some("kitty(0.35)"),
            Ansi16,
            Override,
        ),
        // 2. NO_COLOR beats the query.
        (
            &[("NO_COLOR", "1"), ("TERM", "xterm-256color")],
            &over,
            Some("kitty(0.35)"),
            no_colour,
            Env,
        ),
        // 3. COLORTERM.
        (
            &[("COLORTERM", "truecolor"), ("TERM", "xterm")],
            &over,
            Some("other"),
            Rgb,
            Env,
        ),
        // 4. the TERM allow-list.
        (&[("TERM", "xterm-kitty")], &over, None, Rgb, Env),
        // 5. a query upgrades what steps 6-8 would guess.
        (
            &[("TERM", "xterm-256color")],
            &over,
            Some("kitty(0.35.2)"),
            Rgb,
            Queried,
        ),
        (
            &[("TERM", "xterm-256color")],
            &over,
            Some("WezTerm 20240203"),
            Rgb,
            Queried,
        ),
        (
            &[("TERM", "xterm-256color")],
            &over,
            Some("foot(1.16.2)"),
            Rgb,
            Queried,
        ),
        (
            &[("TERM", "screen-256color")],
            &over,
            Some("zellij 0.41.1"),
            Rgb,
            Queried,
        ),
        (
            &[("TERM", "xterm")],
            &over,
            Some("ghostty 1.0.0"),
            Rgb,
            Queried,
        ),
        // An answer that says nothing about colour changes nothing.
        (
            &[("TERM", "xterm-256color")],
            &over,
            Some("tmux 3.4"),
            Ansi256,
            Env,
        ),
        (&[("TERM", "xterm-256color")], &over, None, Ansi256, Env),
        // 6. 256color.
        (&[("TERM", "screen-256color")], &over, None, Ansi256, Env),
        // 7. unknown TERM keeps the default.
        (&[("TERM", "xterm")], &over, None, Ansi16, Default),
        // 8. dumb: no colour, never asked, never upgraded.
        (
            &[("TERM", "dumb")],
            &over,
            Some("kitty(0.35)"),
            no_colour,
            Env,
        ),
    ];
    for (vars, overrides, version, color, source) in table {
        assert_eq!(
            color_after_version(vars, overrides, *version),
            (*color, *source),
            "{vars:?} {version:?}"
        );
    }
}

#[test]
fn a_query_that_confirms_rgb_upgrades_a_256_guess_and_says_so() {
    let (color, source) = color_after_version(
        &[("TERM", "xterm-256color")],
        &Overrides::default(),
        Some("foot(1.16)"),
    );
    assert_eq!(
        (color, source),
        (pathlamp_term::ColorDepth::Rgb, Source::Query)
    );
}

#[test]
fn a_timeout_with_no_reply_keeps_256_colours() {
    let (engine, start) = sent(xterm(), Query::standard());
    let report = engine.report(after(start, 1000));
    assert_eq!(report.query.state, QueryState::TimedOut);
    assert_eq!(report.caps.color, pathlamp_term::ColorDepth::Ansi256);
    assert_eq!(report.sources.color, Source::Env);
}

fn background_reply(rgb: Rgb) -> Reply {
    Reply::Color {
        slot: ColorSlot::Background,
        rgb,
    }
}

fn foreground_reply(rgb: Rgb) -> Reply {
    Reply::Color {
        slot: ColorSlot::Foreground,
        rgb,
    }
}

const BLACKISH: Rgb = Rgb {
    r: 30,
    g: 30,
    b: 46,
};
const WHITISH: Rgb = Rgb {
    r: 239,
    g: 241,
    b: 245,
};

#[test]
fn the_standard_batch_asks_for_the_background() {
    assert!(
        Query::standard().contains(&Query::Color(ColorSlot::Background)),
        "one batch, no second round trip"
    );
}

/// The ink of a formula follows it, so whoever draws has to hear of it, though
/// nothing that the terminal can do is another.
#[test]
fn the_colour_of_the_text_counts_as_a_change_once_and_after_the_fence_too() {
    let (mut engine, start) = sent(xterm(), Query::standard());
    let before = engine.report(after(start, 5)).caps;
    engine.answer(Reply::PrimaryAttributes(vec![62]), after(start, 5));
    engine.answer(background_reply(BLACKISH), after(start, 6));
    assert!(engine.answer(foreground_reply(WHITISH), after(start, 60)));
    let report = engine.report(after(start, 60));
    assert_eq!(report.query.foreground, Some(WHITISH));
    assert_eq!(report.query.background, Some(BLACKISH));
    assert_eq!(report.query.state, QueryState::Answered);
    assert_eq!(report.caps, before);
    // It was asked for once.
    assert!(!engine.answer(foreground_reply(BLACKISH), after(start, 61)));
    let report = engine.report(after(start, 61));
    assert_eq!(report.query.foreground, Some(WHITISH));
}

#[test]
fn a_dark_background_reply_makes_the_background_dark() {
    let (mut engine, start) = sent(xterm(), Query::standard());
    engine.answer(background_reply(BLACKISH), after(start, 20));
    let report = engine.report(after(start, 20));
    assert_eq!(report.caps.background, Background::Dark);
    assert_eq!(report.sources.background, Source::Query);
    assert_eq!(report.query.background, Some(BLACKISH));
}

#[test]
fn a_light_background_reply_makes_the_background_light() {
    let (mut engine, start) = sent(xterm(), Query::standard());
    assert!(engine.answer(background_reply(WHITISH), after(start, 20)));
    let report = engine.report(after(start, 20));
    assert_eq!(report.caps.background, Background::Light);
    assert_eq!(report.sources.background, Source::Query);
}

#[test]
fn the_background_reply_may_come_after_the_fence() {
    let (mut engine, start) = sent(xterm(), Query::standard());
    engine.answer(Reply::PrimaryAttributes(vec![62]), after(start, 5));
    assert!(engine.answer(background_reply(WHITISH), after(start, 60)));
    assert_eq!(
        engine.report(after(start, 60)).caps.background,
        Background::Light
    );
}

#[test]
fn the_threshold_sits_at_half_the_relative_luminance() {
    // Rec. 709 weights on the eight-bit values as sent, no gamma.
    let grey = |level: u8| Rgb {
        r: level,
        g: level,
        b: level,
    };
    for (rgb, expected) in [
        (grey(0), Background::Dark),
        (grey(127), Background::Dark),
        (grey(128), Background::Light),
        (grey(255), Background::Light),
        // Pure green is bright, pure blue is not.
        (Rgb { r: 0, g: 255, b: 0 }, Background::Light),
        (Rgb { r: 0, g: 0, b: 255 }, Background::Dark),
    ] {
        let (mut engine, start) = sent(xterm(), Query::standard());
        engine.answer(background_reply(rgb), after(start, 1));
        assert_eq!(
            engine.report(after(start, 1)).caps.background,
            expected,
            "{rgb:?}"
        );
    }
}

#[test]
fn with_no_background_reply_the_background_is_dark_by_default() {
    let (engine, start) = sent(xterm(), Query::standard());
    let report = engine.report(after(start, 1000));
    assert_eq!(report.query.state, QueryState::TimedOut);
    assert_eq!(report.caps.background, Background::Dark);
    assert_eq!(report.sources.background, Source::Default);
}

#[test]
fn skipped_leaves_the_background_dark_by_default() {
    let report = Engine::skipped(xterm()).report(Instant::now());
    assert_eq!(report.caps.background, Background::Dark);
    assert_eq!(report.sources.background, Source::Default);
}

#[test]
fn a_background_override_beats_any_reply() {
    let overrides = Overrides {
        background: Some(Background::Light),
        ..Overrides::default()
    };
    let report = env(&[("TERM", "xterm-256color")], &overrides);
    assert_eq!(report.sources.background, Source::Override);
    let (mut engine, start) = sent(report, Query::standard());
    engine.answer(background_reply(BLACKISH), after(start, 1));
    let report = engine.report(after(start, 1));
    assert_eq!(report.caps.background, Background::Light);
    assert_eq!(report.sources.background, Source::Override);
}

/// The report for `vars` after the terminal answered XTVERSION with
/// `version`.
fn after_version(vars: &[(&str, &str)], version: &str) -> CapsReport {
    let (mut engine, start) = sent(env(vars, &Overrides::default()), Query::standard());
    let now = after(start, 20);
    engine.answer(Reply::Version(version.into()), now);
    engine.report(now)
}

#[test]
fn the_vte_reply_counts_only_where_the_variable_would() {
    let xterm = ("TERM", "xterm-256color");
    let cases: &[&[(&str, &str)]] = &[
        &[xterm, ("TMUX", "/nonexistent/tmux,1,0")],
        &[xterm, ("STY", "1.pts-0.host")],
        &[xterm, ("ZELLIJ", "0")],
        &[("TERM", "xterm-kitty")],
        &[("TERM", "xterm-ghostty")],
        &[("TERM", "foot")],
        &[("TERM", "tmux-256color")],
        &[("TERM", "screen-256color")],
        &[("TERM", "rxvt-unicode-256color")],
    ];
    for vars in cases {
        let before = env(vars, &Overrides::default());
        let after = after_version(vars, "VTE(8403)");
        assert_eq!(after.caps, before.caps, "{vars:?}");
        assert_eq!(after.sources, before.sources, "{vars:?}");
    }
}

#[test]
fn when_the_variable_and_the_reply_say_vte_the_source_is_the_environment() {
    let vars = &[("TERM", "xterm-256color"), ("VTE_VERSION", "8403")];
    let before = env(vars, &Overrides::default());
    assert_eq!(before.sources.italic, Source::Env);
    let after = after_version(vars, "VTE(8403)");
    assert_eq!(after.caps, before.caps);
    assert_eq!(after.sources, before.sources);
}

#[test]
fn a_malformed_vte_version_or_reply_is_ignored() {
    let xterm = ("TERM", "xterm-256color");
    let plain = env(&[xterm], &Overrides::default());
    for value in ["+8403", "٨٤٠٣", "VTE(8403)"] {
        let vars = &[xterm, ("VTE_VERSION", value)];
        assert_eq!(env(vars, &Overrides::default()), plain, "{value:?}");
    }
    for version in [
        "vte(8403)",
        "VTE(8403",
        "VTE(+8403)",
        "VTE(8403))",
        "VTE(8403) more",
        "VTE 8403",
        "8403",
    ] {
        let after = after_version(&[xterm], version);
        assert_eq!(after.caps, plain.caps, "{version:?}");
        assert_eq!(after.sources, plain.sources, "{version:?}");
    }
}
