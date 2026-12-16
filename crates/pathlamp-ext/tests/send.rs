//! Sending to a terminal, the pure part: the body as it may leave
//! pathlamp (`Body`), the calls of zellij, tmux, kitty and wezterm,
//! the `[send.<tool>]` tables, which hold `submit` and kitty's `to` and
//! no pane, and the check of a pane given as a string (ext 3,
//! send-adapters, send-adapters-kitty-wezterm and send-pane).

use pathlamp_ext::send::{
    Body, Call, Input, MAX_BYTES, Target, Targets, Tool, calls, calls_to, check_pane,
};
use proptest::prelude::*;

/// The nine bidi embedding, override and isolate characters.
const BIDI: [char; 9] = [
    '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}',
    '\u{2069}',
];

/// Characters a body must not keep, and some it must, mixed into
/// arbitrary text more often than `any::<char>()` would.
fn interesting_char() -> impl Strategy<Value = char> {
    prop_oneof![
        3 => any::<char>(),
        1 => prop::sample::select(vec![
            '\u{1b}', '\r', '\n', '\t', '\u{7f}', '\u{80}', '\u{9b}', '\u{9f}', '\u{0}', '\u{7}',
            '\u{8}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}', '\u{e0000}', '\u{e0041}',
            '\u{e007f}', '\u{fffd}', '^', '[', '~', '2', '0', '1',
        ]),
        1 => (0xe0000u32..=0xe007f).prop_map(|c| char::from_u32(c).unwrap()),
    ]
}

fn any_text() -> impl Strategy<Value = String> {
    prop::collection::vec(interesting_char(), 0..60).prop_map(|cs| cs.into_iter().collect())
}

fn is_forbidden(c: char) -> bool {
    (c.is_control() && c != '\t' && c != '\n')
        || BIDI.contains(&c)
        || ('\u{e0000}'..='\u{e007f}').contains(&c)
}

// Criterion 1: what a body may hold.

proptest! {
    #[test]
    fn a_body_holds_no_control_but_tab_and_line_feed_no_bidi_control_and_no_tag_character(
        text in any_text()
    ) {
        let body = Body::new(&text);
        let bad: Vec<char> = body.as_str().chars().filter(|&c| is_forbidden(c)).collect();
        prop_assert!(bad.is_empty(), "{:?} kept {:?}", body.as_str(), bad);
        prop_assert!(!body.as_str().contains('\u{1b}'), "ESC in {:?}", body.as_str());
        prop_assert!(!body.as_str().contains("\u{1b}[201~"), "paste end in {:?}", body.as_str());
    }

    #[test]
    fn making_a_body_of_a_body_s_text_changes_nothing(text in any_text()) {
        let body = Body::new(&text);
        prop_assert_eq!(Body::new(body.as_str()), body);
    }

    #[test]
    fn letters_digits_spaces_tabs_and_line_feeds_are_unchanged(text in "[A-Za-z0-9 \t\n]{1,80}") {
        let body = Body::new(&text);
        prop_assert_eq!(body.as_str(), text.as_str());
    }
}

#[test]
fn an_esc_a_bare_carriage_return_and_cr_lf_are_made_visible_or_a_line_feed() {
    assert_eq!(Body::new("a\u{1b}[201~\r\nb\rc").as_str(), "a^[[201~\nb^Mc");
}

#[test]
fn a_tag_character_becomes_the_replacement_character() {
    assert_eq!(
        Body::new("a\u{e0041}\u{e0000}b\u{e007f}").as_str(),
        "a\u{fffd}\u{fffd}b\u{fffd}"
    );
}

#[test]
fn the_limit_is_65536_bytes() {
    assert_eq!(MAX_BYTES, 65536);
}

// Criterion 2: the calls carry the body once and whole, the target
// once after its flag, and otherwise only fixed words.

const BUFFER: &str = "pathlamp-test-1";

/// The target of one send: `pane`, which the tool accepts.
fn target_of(tool: Tool, pane: &str, submit: bool) -> Target {
    assert_eq!(check_pane(tool, pane), Ok(()), "{pane:?}");
    Target {
        target: pane.to_owned(),
        submit,
    }
}

fn zellij_pane() -> impl Strategy<Value = String> {
    ("(terminal_|plugin_)?", "[0-9]{1,6}").prop_map(|(prefix, n)| format!("{prefix}{n}"))
}

fn tmux_pane() -> impl Strategy<Value = String> {
    "[%@$A-Za-z0-9_][A-Za-z0-9_.:%@$]{0,12}"
}

/// Checks the shape of `calls`: the body went out once, every flag in
/// `flags` is followed by its one value, and every other word is one of
/// `fixed`.
fn check_calls(
    tool: Tool,
    calls: &[Call],
    body: &Body,
    flags: &[(&str, &str)],
    fixed: &[&str],
) -> Result<(), TestCaseError> {
    let program = match tool {
        Tool::Zellij => "zellij",
        Tool::Tmux => "tmux",
        Tool::Kitty => "kitten",
        Tool::Wezterm => "wezterm",
    };
    let mut bodies = 0;
    prop_assert!(!calls.is_empty(), "no calls");
    for call in calls {
        prop_assert_eq!(call.argv.first().map(String::as_str), Some(program));
        let mut i = 1;
        while i < call.argv.len() {
            let word = call.argv[i].as_str();
            if word == "--" {
                prop_assert_eq!(i + 2, call.argv.len(), "the body ends {:?}", &call.argv);
                prop_assert_eq!(call.argv[i + 1].as_str(), body.as_str());
                bodies += 1;
                i += 2;
            } else if let Some((flag, value)) = flags.iter().find(|(flag, _)| *flag == word) {
                prop_assert!(i + 1 < call.argv.len(), "{} without a value", flag);
                prop_assert_eq!(call.argv[i + 1].as_str(), *value);
                i += 2;
            } else {
                prop_assert!(
                    fixed.contains(&word),
                    "{:?} is not one of {}'s fixed words in {:?}",
                    word,
                    program,
                    &call.argv
                );
                i += 1;
            }
        }
        if let Input::Body(input) = &call.input {
            prop_assert_eq!(input, body);
            bodies += 1;
        }
    }
    prop_assert_eq!(
        bodies,
        1,
        "the body went out {} times in {:?}",
        bodies,
        calls
    );
    Ok(())
}

fn kitty_match() -> impl Strategy<Value = String> {
    prop_oneof![
        "id:[0-9]{1,6}",
        "(title|cwd|env):[A-Za-z0-9 ._:=/]{1,16}",
        "[A-Za-z0-9][A-Za-z0-9 ._:=/]{0,16}",
    ]
}

fn kitty_socket() -> impl Strategy<Value = Option<String>> {
    prop::option::of(prop_oneof![
        "unix:/nonexistent/[a-z0-9]{1,8}",
        "tcp:localhost:[0-9]{4}",
        "unix:@[a-z]{1,8}"
    ])
}

proptest! {
    #[test]
    fn zellij_calls_carry_the_body_once_after_a_double_dash_and_the_pane_after_its_flag(
        text in any_text().prop_filter("not empty", |t| !t.is_empty()),
        pane in zellij_pane(),
        submit in any::<bool>(),
    ) {
        let target = target_of(Tool::Zellij, &pane, submit);
        let body = Body::new(&text);
        let calls = calls(Tool::Zellij, &target, &body, BUFFER);
        check_calls(
            Tool::Zellij,
            &calls,
            &body,
            &[("--pane-id", &pane)],
            &["action", "paste", "write", "13"],
        )?;
    }

    #[test]
    fn tmux_calls_carry_the_body_once_as_an_input_and_the_pane_after_its_flag(
        text in any_text().prop_filter("not empty", |t| !t.is_empty()),
        pane in tmux_pane(),
        submit in any::<bool>(),
    ) {
        let target = target_of(Tool::Tmux, &pane, submit);
        let body = Body::new(&text);
        let calls = calls(Tool::Tmux, &target, &body, BUFFER);
        check_calls(
            Tool::Tmux,
            &calls,
            &body,
            &[("-t", &pane)],
            &[
                "load-buffer", "paste-buffer", "delete-buffer", "send-keys", "-b", BUFFER, "-",
                "-p", "-d", "Enter",
            ],
        )?;
    }
}

proptest! {
    #[test]
    fn kitty_calls_carry_the_body_once_as_an_input_the_match_and_the_socket_after_their_flags(
        text in any_text().prop_filter("not empty", |t| !t.is_empty()),
        pattern in kitty_match(),
        socket in kitty_socket(),
        submit in any::<bool>(),
    ) {
        let target = target_of(Tool::Kitty, &pattern, submit);
        let body = Body::new(&text);
        let calls = calls_to(Tool::Kitty, &target, &body, BUFFER, socket.as_deref());
        let mut flags = vec![("--match", pattern.as_str())];
        if let Some(to) = &socket {
            flags.push(("--to", to.as_str()));
        }
        check_calls(
            Tool::Kitty,
            &calls,
            &body,
            &flags,
            &["@", "send-text", "--bracketed-paste", "enable", "--stdin"],
        )?;
    }

    #[test]
    fn wezterm_calls_carry_the_body_once_as_an_input_and_the_pane_after_its_flag(
        text in any_text().prop_filter("not empty", |t| !t.is_empty()),
        pane in "(0|[1-9][0-9]{0,5})",
        submit in any::<bool>(),
    ) {
        let target = target_of(Tool::Wezterm, &pane, submit);
        let body = Body::new(&text);
        let calls = calls(Tool::Wezterm, &target, &body, BUFFER);
        check_calls(
            Tool::Wezterm,
            &calls,
            &body,
            &[("--pane-id", &pane)],
            &["cli", "send-text", "--no-paste"],
        )?;
    }
}

proptest! {
    #[test]
    fn any_pane_the_check_accepts_is_one_argument_directly_after_its_flag(
        text in any_text().prop_filter("not empty", |t| !t.is_empty()),
        pane in any_text().prop_filter("not empty", |t| !t.is_empty()),
        submit in any::<bool>(),
    ) {
        for (tool, flag, program_words) in [
            (Tool::Zellij, "--pane-id", &["action", "paste", "write", "13"][..]),
            (Tool::Tmux, "-t", &[
                "load-buffer", "paste-buffer", "delete-buffer", "send-keys", "-b", BUFFER, "-",
                "-p", "-d", "Enter",
            ][..]),
            (Tool::Kitty, "--match", &["@", "send-text", "--bracketed-paste", "enable", "--stdin"][..]),
            (Tool::Wezterm, "--pane-id", &["cli", "send-text", "--no-paste"][..]),
        ] {
            if check_pane(tool, &pane).is_err() {
                continue;
            }
            let target = Target { target: pane.clone(), submit };
            let body = Body::new(&text);
            let made = calls(tool, &target, &body, BUFFER);
            check_calls(tool, &made, &body, &[(flag, &pane)], program_words)?;
        }
    }

    #[test]
    fn a_string_that_starts_with_a_dash_is_empty_or_holds_a_control_character_is_no_pane(
        rest in any_text(),
    ) {
        for tool in Tool::ALL {
            let dashed = format!("-{rest}");
            let controlled = format!("1{rest}\u{7}");
            prop_assert!(check_pane(tool, &dashed).is_err());
            prop_assert!(check_pane(tool, &controlled).is_err());
            prop_assert!(check_pane(tool, "").is_err());
        }
    }
}

// The calls themselves (criteria 3, 4 and 6 at this level).

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

fn target(text: &str, submit: bool) -> Target {
    Target {
        target: text.to_owned(),
        submit,
    }
}

#[test]
fn zellij_is_one_paste_with_the_body_one_argument_after_a_double_dash() {
    let body = Body::new("-hi there");
    assert_eq!(
        calls(Tool::Zellij, &target("terminal_3", false), &body, BUFFER),
        [Call {
            argv: words(&[
                "zellij",
                "action",
                "paste",
                "--pane-id",
                "terminal_3",
                "--",
                "-hi there"
            ]),
            input: Input::Nothing,
            cleanup: false,
        }]
    );
}

#[test]
fn zellij_with_submit_writes_a_carriage_return_after_the_paste() {
    let body = Body::new("x");
    let calls = calls(Tool::Zellij, &target("7", true), &body, BUFFER);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(
        calls[1],
        Call {
            argv: words(&["zellij", "action", "write", "--pane-id", "7", "13"]),
            input: Input::Nothing,
            cleanup: false,
        }
    );
}

#[test]
fn tmux_loads_a_named_buffer_from_its_input_pastes_and_deletes_it_and_cleans_up_on_failure() {
    let body = Body::new("line one\nline two");
    let calls = calls(Tool::Tmux, &target("%3", false), &body, BUFFER);
    let main: Vec<&Call> = calls.iter().filter(|c| !c.cleanup).collect();
    let cleanup: Vec<&Call> = calls.iter().filter(|c| c.cleanup).collect();
    assert_eq!(
        main,
        [
            &Call {
                argv: words(&["tmux", "load-buffer", "-b", BUFFER, "-"]),
                input: Input::Body(body.clone()),
                cleanup: false,
            },
            &Call {
                argv: words(&["tmux", "paste-buffer", "-p", "-d", "-b", BUFFER, "-t", "%3"]),
                input: Input::Nothing,
                cleanup: false,
            },
        ]
    );
    assert_eq!(
        cleanup,
        [&Call {
            argv: words(&["tmux", "delete-buffer", "-b", BUFFER]),
            input: Input::Nothing,
            cleanup: true,
        }]
    );
}

#[test]
fn tmux_with_submit_sends_enter_to_the_pane_after_the_paste() {
    let body = Body::new("x");
    let calls = calls(Tool::Tmux, &target("%3", true), &body, BUFFER);
    let main: Vec<&Call> = calls.iter().filter(|c| !c.cleanup).collect();
    assert_eq!(main.len(), 3, "{calls:?}");
    assert_eq!(
        main[2],
        &Call {
            argv: words(&["tmux", "send-keys", "-t", "%3", "Enter"]),
            input: Input::Nothing,
            cleanup: false,
        }
    );
}

// The tables hold `submit` and kitty's `to`, never a pane (send-pane).

fn applied(files: &[&str]) -> (Targets, Vec<Vec<pathlamp_ext::Issue>>) {
    let mut targets = Targets::default();
    let issues = files.iter().map(|file| targets.apply(file)).collect();
    (targets, issues)
}

#[test]
fn a_table_gives_submit_and_it_is_off_by_default_and_with_no_table() {
    let (targets, issues) =
        applied(&["[send.zellij]\n\n[send.tmux]\nsubmit = true\n[send.kitty]\nsubmit = false\n"]);
    assert_eq!(issues, [vec![]]);
    assert!(!targets.submit(Tool::Zellij));
    assert!(targets.submit(Tool::Tmux));
    assert!(!targets.submit(Tool::Kitty));
    assert!(!targets.submit(Tool::Wezterm), "no table, no submit");
}

#[test]
fn zellij_accepts_terminal_n_plugin_n_and_n() {
    for pane in ["terminal_3", "plugin_12", "0", "42"] {
        assert_eq!(check_pane(Tool::Zellij, pane), Ok(()), "{pane}");
    }
}

#[test]
fn a_later_file_replaces_an_earlier_one_per_tool() {
    let (targets, _) = applied(&[
        "[send.zellij]\nsubmit = true\n[send.tmux]\nsubmit = true\n",
        "[send.zellij]\nsubmit = false\n",
    ]);
    assert!(!targets.submit(Tool::Zellij));
    assert!(targets.submit(Tool::Tmux));
}

/// The one issue of `file`, which must be on `line`.
fn one_issue_on(file: &str, line: usize) -> Targets {
    let (targets, issues) = applied(&[file]);
    assert_eq!(issues[0].len(), 1, "{file}: {issues:?}");
    assert_eq!(issues[0][0].line, line, "{file}: {issues:?}");
    targets
}

#[test]
fn a_submit_that_is_not_true_or_false_is_an_issue_on_its_line() {
    one_issue_on("[send.zellij]\n\nsubmit = \"later\"\n", 3);
}

#[test]
fn a_key_the_table_does_not_have_is_an_issue_on_its_line_and_no_key_names_a_pane() {
    one_issue_on("[send.tmux]\nsubmit = true\n\ncolour = \"red\"\n", 4);
    for (table, key) in [
        ("zellij", "pane_id = \"terminal_3\""),
        ("zellij", "pane = \"terminal_3\""),
        ("tmux", "pane = \"%3\""),
        ("kitty", "match = \"id:7\""),
        ("wezterm", "pane_id = 7"),
    ] {
        let targets = one_issue_on(&format!("[send.{table}]\n{key}\n"), 2);
        assert!(!targets.submit(Tool::named(table).unwrap()), "{table}");
    }
}

#[test]
fn a_misspelt_key_of_a_send_table_says_which_was_meant() {
    let (_, issues) = applied(&["[send.zellij]\nsubmt = true\n[send.kitty]\ntoo = \"unix:/s\"\n"]);
    let messages: Vec<(usize, &str)> = issues[0]
        .iter()
        .map(|i| (i.line, i.message.as_str()))
        .collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(messages[0].0, 2);
    assert!(
        messages[0].1.contains("did you mean `submit`?"),
        "{}",
        messages[0].1
    );
    assert_eq!(messages[1].0, 4);
    assert!(
        messages[1].1.contains("did you mean `to`?"),
        "{}",
        messages[1].1
    );
}

#[test]
fn a_pane_key_gets_no_hint_since_nothing_is_close() {
    let (_, issues) = applied(&["[send.zellij]\npane_id = \"terminal_3\"\n"]);
    assert_eq!(issues[0].len(), 1, "{issues:?}");
    assert!(!issues[0][0].message.contains("did you mean"));
    assert!(issues[0][0].message.contains("user.send_pane"));
}

#[test]
fn a_misspelt_tool_says_which_was_meant() {
    let (_, issues) = applied(&["[send.zelij]\nsubmit = true\n"]);
    assert_eq!(issues[0].len(), 1, "{issues:?}");
    assert_eq!(issues[0][0].line, 1);
    assert!(
        issues[0][0].message.contains("did you mean `send.zellij`?"),
        "{}",
        issues[0][0].message
    );
}

#[test]
fn a_pane_the_check_refuses_says_why() {
    for (tool, pane) in [
        (Tool::Tmux, "-t%3"),
        (Tool::Zellij, "-3"),
        (Tool::Tmux, ""),
        (Tool::Kitty, "id:\u{7}7"),
        (Tool::Tmux, "%3\n"),
    ] {
        let why = check_pane(tool, pane).expect_err(pane);
        assert!(!why.is_empty(), "{pane:?}");
    }
    assert!(check_pane(Tool::Tmux, "-t%3").unwrap_err().contains('-'));
}

#[test]
fn a_zellij_pane_of_another_shape_is_refused() {
    for pane in [
        "pane_3",
        "terminal_",
        "terminal_x",
        "3a",
        "",
        "terminal 3",
        "window",
    ] {
        assert!(check_pane(Tool::Zellij, pane).is_err(), "{pane}");
    }
}

#[test]
fn the_templates_table_is_skipped_without_an_issue() {
    let (targets, issues) = applied(&[
        "[send.templates.mine]\ntext = \"do {selection}\"\n[send.templates.other]\nwhatever = 1\n",
    ]);
    assert_eq!(issues, [vec![]]);
    assert!(!targets.submit(Tool::Zellij));
}

// kitty and wezterm (ext 3, send-adapters-kitty-wezterm).

#[test]
fn kitty_is_one_send_text_with_the_body_on_its_input_marked_as_a_paste() {
    let body = Body::new("a\u{1b}b");
    let target = target("id:7", false);
    assert_eq!(
        calls_to(
            Tool::Kitty,
            &target,
            &body,
            BUFFER,
            Some("unix:/nonexistent/kitty")
        ),
        [Call {
            argv: words(&[
                "kitten",
                "@",
                "--to",
                "unix:/nonexistent/kitty",
                "send-text",
                "--match",
                "id:7",
                "--bracketed-paste",
                "enable",
                "--stdin"
            ]),
            input: Input::Body(body.clone()),
            cleanup: false,
        }]
    );
    assert_eq!(body.as_str(), "a^[b");
    assert_eq!(
        calls_to(Tool::Kitty, &target, &body, BUFFER, None)[0].argv,
        words(&[
            "kitten",
            "@",
            "send-text",
            "--match",
            "id:7",
            "--bracketed-paste",
            "enable",
            "--stdin"
        ])
    );
}

#[test]
fn kitty_with_submit_sends_a_carriage_return_as_a_call_of_its_own() {
    let body = Body::new("x");
    let calls = calls_to(
        Tool::Kitty,
        &target("id:7", true),
        &body,
        BUFFER,
        Some("unix:/nonexistent/kitty"),
    );
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(
        calls[1],
        Call {
            argv: words(&[
                "kitten",
                "@",
                "--to",
                "unix:/nonexistent/kitty",
                "send-text",
                "--match",
                "id:7",
                "--stdin"
            ]),
            input: Input::Return,
            cleanup: false,
        }
    );
}

#[test]
fn wezterm_is_one_paste_with_the_body_on_its_input() {
    let body = Body::new("line one\nline two");
    assert_eq!(
        calls(Tool::Wezterm, &target("7", false), &body, BUFFER),
        [Call {
            argv: words(&["wezterm", "cli", "send-text", "--pane-id", "7"]),
            input: Input::Body(body.clone()),
            cleanup: false,
        }]
    );
}

#[test]
fn wezterm_with_submit_sends_a_carriage_return_without_paste_as_a_call_of_its_own() {
    let body = Body::new("x");
    let calls = calls(Tool::Wezterm, &target("7", true), &body, BUFFER);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(
        calls[1],
        Call {
            argv: words(&[
                "wezterm",
                "cli",
                "send-text",
                "--no-paste",
                "--pane-id",
                "7"
            ]),
            input: Input::Return,
            cleanup: false,
        }
    );
}

#[test]
fn the_kitty_and_wezterm_tables_give_submit_and_kitty_its_socket() {
    let (targets, issues) = applied(&[
        "[send.kitty]\nto = \"unix:/nonexistent/kitty\"\nsubmit = true\n\n[send.wezterm]\nsubmit = false\n",
    ]);
    assert_eq!(issues, [vec![]]);
    assert!(targets.submit(Tool::Kitty));
    assert_eq!(targets.socket(Tool::Kitty), Some("unix:/nonexistent/kitty"));
    assert!(targets.is_usable(Tool::Kitty));
    assert!(!targets.submit(Tool::Wezterm));
    assert_eq!(targets.socket(Tool::Wezterm), None);
    assert_eq!(Tool::named("kitty"), Some(Tool::Kitty));
    assert_eq!(Tool::named("wezterm"), Some(Tool::Wezterm));
}

#[test]
fn a_kitty_table_without_to_has_no_socket_and_a_later_file_replaces_it_whole() {
    let (targets, _) = applied(&["[send.kitty]\nsubmit = true\n"]);
    assert_eq!(targets.socket(Tool::Kitty), None);
    let (targets, _) = applied(&[
        "[send.kitty]\nto = \"unix:/nonexistent/a\"\n",
        "[send.kitty]\nsubmit = true\n",
    ]);
    assert!(targets.submit(Tool::Kitty));
    assert_eq!(targets.socket(Tool::Kitty), None);
}

#[test]
fn a_wezterm_pane_that_is_not_a_number_is_refused() {
    for value in ["abc", "-1", "1.5", "true", "", "7 8"] {
        assert!(check_pane(Tool::Wezterm, value).is_err(), "{value}");
    }
    assert_eq!(check_pane(Tool::Wezterm, "7"), Ok(()));
}

#[test]
fn a_kitty_match_that_starts_with_a_dash_is_refused_and_a_to_that_does_is_an_issue() {
    assert!(check_pane(Tool::Kitty, "-x").is_err());
    assert_eq!(check_pane(Tool::Kitty, "cmdline:claude"), Ok(()));
    let targets = one_issue_on("[send.kitty]\nsubmit = true\nto = \"--password\"\n", 3);
    assert_eq!(targets.socket(Tool::Kitty), None);
    assert!(
        !targets.is_usable(Tool::Kitty),
        "a bad `to` is not sent around"
    );
}

#[test]
fn a_key_a_kitty_or_wezterm_table_does_not_have_is_an_issue_on_its_line() {
    one_issue_on("[send.kitty]\nsubmit = true\nwhere = \"1\"\n", 3);
    one_issue_on("[send.wezterm]\nsubmit = true\nto = \"unix:/x\"\n", 3);
}

#[test]
fn a_to_that_is_empty_or_holds_a_control_character_is_an_issue_naming_why() {
    for to in ["", "a\\nb", "unix:/x\\u0007"] {
        let file = format!("[send.kitty]\nsubmit = true\nto = \"{to}\"\n");
        let (targets, issues) = applied(&[&file]);
        assert_eq!(issues[0].len(), 1, "{to:?}: {issues:?}");
        assert!(
            issues[0][0]
                .message
                .contains("not empty and with no control"),
            "{to:?}: {issues:?}"
        );
        assert_eq!(targets.socket(Tool::Kitty), None, "{to:?}");
        assert!(!targets.is_usable(Tool::Kitty), "{to:?}");
    }
    let (targets, issues) = applied(&["[send.kitty]\nto = \"-x\"\n"]);
    assert!(issues[0][0].message.contains("must not start with `-`"));
    assert_eq!(targets.socket(Tool::Kitty), None);
}
