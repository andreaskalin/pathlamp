//! The pane list, the pure part (ext 3, send-panes-zellij): zellij's
//! `list-panes --json --all` read into panes whose strings are made
//! safe, their order, the rows of the `results` document, and the check
//! before a pairing and a send. The output is another program's, and a
//! title is whatever a program in that pane printed: untrusted text.

use std::path::Path;

use pathlamp_ext::panes::{Pane, Unreadable, Verdict, check, find, order, parse_zellij, rows};
use proptest::prelude::*;
use serde_json::{Map, Value, json};

/// The nine bidi embedding, override and isolate characters.
const BIDI: [char; 9] = [
    '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}',
    '\u{2069}',
];

/// A character no string of a pane may hold: a control character, a
/// bidi control or a tag character.
fn is_unsafe(c: char) -> bool {
    c.is_control() || BIDI.contains(&c) || ('\u{e0000}'..='\u{e007f}').contains(&c)
}

/// Characters a pane's strings must not keep, and some they may, mixed
/// into arbitrary text more often than `any::<char>()` would.
fn interesting_char() -> impl Strategy<Value = char> {
    prop_oneof![
        3 => any::<char>(),
        1 => prop::sample::select(vec![
            '\u{1b}', '\r', '\n', '\t', '\u{7f}', '\u{80}', '\u{9b}', '\u{9f}', '\u{0}', '\u{7}',
            '\u{8}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}', '\u{e0000}', '\u{e0041}',
            '\u{e007f}', '\u{fffd}', '/', '~', 'é', ' ',
        ]),
        1 => (0xe0000u32..=0xe007f).prop_map(|c| char::from_u32(c).unwrap()),
    ]
}

/// Any text, up to 90 characters: longer than a title is shown.
fn any_text() -> impl Strategy<Value = String> {
    prop::collection::vec(interesting_char(), 0..90).prop_map(|chars| chars.into_iter().collect())
}

/// A terminal pane as zellij 0.45.1 lists it (`list-panes --json
/// --all`, read 2026-12-15), without the fields of its geometry.
fn entry(id: u64, command: &str, cwd: &str, title: &str, tab: &str) -> Value {
    json!({
        "id": id,
        "is_plugin": false,
        "is_focused": false,
        "is_fullscreen": false,
        "is_floating": false,
        "is_suppressed": false,
        "title": title,
        "exited": false,
        "exit_status": null,
        "is_held": false,
        "terminal_command": command,
        "plugin_url": null,
        "is_selectable": true,
        "tab_id": 0,
        "tab_position": 0,
        "tab_name": tab,
        "pane_command": command,
        "pane_cwd": cwd,
    })
}

/// A plugin pane as zellij 0.45.1 lists it; its id is counted apart
/// from the terminal panes', so `0` is also a terminal pane's.
fn plugin(id: u64) -> Value {
    json!({
        "id": id,
        "is_plugin": true,
        "is_focused": false,
        "title": "tab-bar",
        "exited": false,
        "exit_status": null,
        "terminal_command": null,
        "plugin_url": "tab-bar",
        "tab_id": 0,
        "tab_position": 0,
        "tab_name": "Tab #1",
    })
}

fn parse(list: &Value, own: Option<&str>) -> Result<Vec<Pane>, Unreadable> {
    parse_zellij(list.to_string().as_bytes(), own)
}

fn ids(panes: &[Pane]) -> Vec<&str> {
    panes.iter().map(|pane| pane.id.as_str()).collect()
}

/// Whether `id` is `terminal_N`, N a number.
fn is_terminal_id(id: &str) -> bool {
    id.strip_prefix("terminal_")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

// Criterion 1: what the document and the result hold.

proptest! {
    #[test]
    fn the_panes_and_the_rows_hold_no_unsafe_character_one_row_per_pane_and_no_title_over_60(
        fields in prop::collection::vec((any_text(), any_text(), any_text(), any_text()), 0..8),
    ) {
        let list = Value::Array(
            fields
                .iter()
                .enumerate()
                .map(|(n, (title, command, directory, tab))| {
                    entry(n as u64, command, directory, title, tab)
                })
                .collect(),
        );
        let mut panes = parse(&list, None).expect("a list zellij could print");
        prop_assert_eq!(panes.len(), fields.len());
        for pane in &panes {
            for text in [&pane.id, &pane.command, &pane.directory, &pane.title, &pane.tab] {
                let bad: Vec<char> = text.chars().filter(|&c| is_unsafe(c)).collect();
                prop_assert!(bad.is_empty(), "{:?} kept {:?}", text, bad);
            }
            prop_assert!(pane.title.chars().count() <= 60, "{:?}", pane.title);
        }
        order(&mut panes, Path::new("/home/r/project"));
        let paired = panes.first().map(|pane| pane.id.clone());
        let text = rows(&panes, paired.as_deref(), Some(Path::new("/home/r"))).join("\n");
        let bad: Vec<char> = text.chars().filter(|&c| c != '\n' && is_unsafe(c)).collect();
        prop_assert!(bad.is_empty(), "{:?} kept {:?}", text, bad);
        let lines: Vec<&str> = text.split('\n').collect();
        prop_assert_eq!(lines.len(), panes.len() + 1, "{:?}", text);
        for (line, pane) in lines[1..].iter().zip(&panes) {
            let rest = line.strip_prefix(pane.id.as_str());
            prop_assert!(
                rest.is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit())),
                "{:?} does not start with {}",
                line,
                pane.id
            );
        }
    }
}

// Criterion 2: the parser, given any JSON value.

/// A JSON leaf, often one of the values the fields of a pane hold.
fn leaf() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (0u64..12).prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        any::<f64>().prop_map(|f| json!(f)),
        prop::sample::select(vec![
            "terminal_3",
            "3",
            "plugin_1",
            "../x",
            "",
            "true",
            "-1"
        ])
        .prop_map(Value::from),
        any_text().prop_map(Value::from),
    ]
}

/// The keys of a pane entry, and others.
fn key() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::sample::select(vec![
            "id", "is_plugin", "exited", "title", "pane_command", "pane_cwd", "tab_name",
            "terminal_command",
        ])
        .prop_map(str::to_owned),
        1 => ".{0,6}",
    ]
}

/// Any JSON value, objects often with the keys of a pane.
fn any_json() -> impl Strategy<Value = Value> {
    leaf().prop_recursive(4, 64, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..8).prop_map(Value::Array),
            prop::collection::vec((key(), inner), 0..8)
                .prop_map(|fields| Value::Object(fields.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// A list of entries shaped like zellij's, each field any leaf.
fn any_list() -> impl Strategy<Value = Value> {
    prop::collection::vec(prop::collection::vec((key(), leaf()), 0..9), 0..10).prop_map(|entries| {
        Value::Array(
            entries
                .into_iter()
                .map(|fields| Value::Object(fields.into_iter().collect()))
                .collect(),
        )
    })
}

/// Whether `value`, an entry's `id`, can be the id `n`.
fn names(value: &Value, n: u64) -> bool {
    value.as_u64() == Some(n)
        || value.as_f64() == Some(n as f64)
        || value
            .as_str()
            .is_some_and(|s| s == n.to_string() || s == format!("terminal_{n}"))
}

proptest! {
    #[test]
    fn the_parser_never_panics_and_returns_only_live_terminal_panes_that_are_not_the_viewer_s(
        list in prop_oneof![any_json(), any_list()],
        own in prop::option::of((0u64..12).prop_map(|n| n.to_string())),
    ) {
        let Ok(panes) = parse(&list, own.as_deref()) else {
            return Ok(());
        };
        let entries = list.as_array().cloned().unwrap_or_default();
        for pane in &panes {
            prop_assert!(is_terminal_id(&pane.id), "{:?}", pane.id);
            let n: u64 = pane.id["terminal_".len()..].parse().unwrap();
            prop_assert!(own.as_deref() != Some(n.to_string().as_str()), "own pane {:?}", pane.id);
            let live = entries.iter().any(|entry| {
                entry.get("id").is_some_and(|id| names(id, n))
                    && entry.get("is_plugin") != Some(&Value::Bool(true))
                    && entry.get("exited") != Some(&Value::Bool(true))
            });
            prop_assert!(live, "{:?} is no live terminal pane of {}", pane.id, list);
        }
    }

    #[test]
    fn any_bytes_give_panes_or_an_error_and_never_a_panic(
        bytes in prop::collection::vec(any::<u8>(), 0..200),
    ) {
        let _ = parse_zellij(&bytes, Some("1"));
    }
}

#[test]
fn a_list_as_zellij_prints_it_gives_its_terminal_pane_and_not_the_plugins_of_the_same_id() {
    let list = json!([
        plugin(0),
        plugin(1),
        entry(0, "/bin/sh", "/home/r/project", "Pane #1", "Tab #1"),
    ]);
    assert_eq!(
        parse(&list, None).unwrap(),
        [Pane {
            id: "terminal_0".to_owned(),
            command: "/bin/sh".to_owned(),
            directory: "/home/r/project".to_owned(),
            title: "Pane #1".to_owned(),
            tab: "Tab #1".to_owned(),
        }]
    );
}

#[test]
fn only_the_id_is_needed_and_a_field_zellij_does_not_give_is_empty() {
    let list = json!([
        {"id": 7},
        {"id": 8, "is_plugin": false, "exited": false, "pane_command": null, "pane_cwd": null,
         "title": "t", "tab_name": "x"},
    ]);
    let panes = parse(&list, None).unwrap();
    assert_eq!(
        panes[0],
        Pane {
            id: "terminal_7".to_owned(),
            command: String::new(),
            directory: String::new(),
            title: String::new(),
            tab: String::new(),
        }
    );
    assert_eq!(
        (panes[1].command.as_str(), panes[1].directory.as_str()),
        ("", "")
    );
    assert_eq!(panes.len(), 2);
}

#[test]
fn exited_panes_plugin_panes_and_the_viewer_s_own_are_left_out() {
    let mut exited = entry(1, "claude", "/", "gone", "t");
    exited["exited"] = json!(true);
    let list = json!([
        entry(0, "/bin/sh", "/", "a", "t"),
        exited,
        plugin(2),
        entry(3, "pathlamp", "/", "me", "t"),
        entry(30, "/bin/sh", "/", "b", "t"),
    ]);
    assert_eq!(
        ids(&parse(&list, Some("3")).unwrap()),
        ["terminal_0", "terminal_30"]
    );
    assert_eq!(
        ids(&parse(&list, None).unwrap()),
        ["terminal_0", "terminal_3", "terminal_30"]
    );
}

#[test]
fn an_entry_whose_id_cannot_be_terminal_n_is_dropped() {
    let mut list = Vec::new();
    for id in [
        json!(-1),
        json!("../x"),
        json!("3; rm"),
        json!(1.5),
        json!(null),
    ] {
        let mut odd = entry(0, "/bin/sh", "/", "odd", "t");
        odd["id"] = id;
        list.push(odd);
    }
    list.push(json!({"is_plugin": false, "title": "no id"}));
    list.push(entry(4, "/bin/sh", "/", "fine", "t"));
    assert_eq!(
        ids(&parse(&Value::Array(list), None).unwrap()),
        ["terminal_4"]
    );
}

#[test]
fn output_that_is_not_the_json_expected_is_unreadable() {
    for output in [
        &b"not json"[..],
        b"",
        b"[{\"id\": 1}",
        b"{\"panes\": []}",
        b"\"terminal_1\"",
    ] {
        assert!(
            parse_zellij(output, None).is_err(),
            "{:?}",
            String::from_utf8_lossy(output)
        );
    }
    assert_eq!(parse_zellij(b"[]", None), Ok(Vec::new()));
}

#[test]
fn output_over_1_mib_is_too_long_even_when_it_is_a_list() {
    let list = json!([entry(1, "/bin/sh", "/", "a", "t")]).to_string();
    let at_limit = format!("{list}{}", " ".repeat((1 << 20) - list.len()));
    assert_eq!(at_limit.len(), 1 << 20);
    assert_eq!(
        ids(&parse_zellij(at_limit.as_bytes(), None).unwrap()),
        ["terminal_1"]
    );
    let over = format!("{at_limit} ");
    assert_eq!(
        parse_zellij(over.as_bytes(), None),
        Err(Unreadable::TooLong)
    );
}

// Criterion 4: an escape in a title is shown, not run.

#[test]
fn an_escape_in_a_title_or_a_command_becomes_visible_characters() {
    let list = json!([entry(
        1,
        "a\u{1b}[31mb",
        "/srv/\u{202e}x",
        "\u{1b}]0;x\u{7}claude",
        "tab\r\n2"
    )]);
    let pane = &parse(&list, None).unwrap()[0];
    assert_eq!(pane.title, "^[]0;x^Gclaude");
    assert_eq!(pane.command, "a^[[31mb");
    assert!(!pane.directory.contains('\u{202e}'), "{:?}", pane.directory);
    assert!(!pane.tab.contains(['\r', '\n']), "{:?}", pane.tab);
}

#[test]
fn a_title_is_cut_to_60_characters_after_it_is_made_safe() {
    let long = "é".repeat(100);
    let escapes = "\u{1b}".repeat(40);
    let list = json!([
        entry(1, "c", "/", &long, "t"),
        entry(2, "c", "/", &escapes, "t"),
        entry(3, "c", "/", &"x".repeat(60), "t"),
    ]);
    let panes = parse(&list, None).unwrap();
    assert!(panes[0].title.chars().count() <= 60, "{:?}", panes[0].title);
    assert!(
        panes[0].title.starts_with(&"é".repeat(59)),
        "{:?}",
        panes[0].title
    );
    assert!(panes[1].title.chars().count() <= 60, "{:?}", panes[1].title);
    assert!(panes[1].title.starts_with("^[^[^["), "{:?}", panes[1].title);
    assert_eq!(panes[2].title, "x".repeat(60));
    // Only the title is cut.
    let command = "c".repeat(100);
    let pane = &parse(&json!([entry(4, &command, "/", "t", "t")]), None).unwrap()[0];
    assert_eq!(pane.command, command);
}

// Criterion 3 and 4, the order: agents first, then the panes under the
// viewer's root, then by id; the title is never sorted by.

fn pane(id: &str, command: &str, directory: &str, title: &str) -> Pane {
    Pane {
        id: id.to_owned(),
        command: command.to_owned(),
        directory: directory.to_owned(),
        title: title.to_owned(),
        tab: "Tab #1".to_owned(),
    }
}

fn ordered(mut panes: Vec<Pane>, root: &str) -> Vec<String> {
    order(&mut panes, Path::new(root));
    panes.into_iter().map(|pane| pane.id).collect()
}

#[test]
fn panes_whose_program_is_a_known_agent_come_first_whatever_their_arguments_and_path() {
    let panes = vec![
        pane("terminal_0", "/bin/bash", "/srv", "claude"),
        pane("terminal_1", "/usr/local/bin/claude --resume", "/srv", "a"),
        pane("terminal_2", "codex", "/srv", "b"),
        pane("terminal_3", "gemini -m pro", "/srv", "c"),
        pane("terminal_4", "aider", "/srv", "d"),
        pane("terminal_5", "/opt/opencode", "/srv", "e"),
        pane("terminal_6", "claudette", "/srv", "f"),
        pane("terminal_7", "vim claude.md", "/srv", "g"),
        pane("terminal_8", "", "/srv", "h"),
    ];
    assert_eq!(
        ordered(panes, "/home/r/project"),
        [
            "terminal_1",
            "terminal_2",
            "terminal_3",
            "terminal_4",
            "terminal_5",
            "terminal_0",
            "terminal_6",
            "terminal_7",
            "terminal_8",
        ]
    );
}

#[test]
fn a_title_of_claude_on_a_shell_sorts_as_a_shell() {
    let panes = vec![
        pane("terminal_1", "/bin/bash", "/srv", "claude"),
        pane("terminal_5", "claude", "/srv", "bash"),
    ];
    assert_eq!(
        ordered(panes, "/home/r/project"),
        ["terminal_5", "terminal_1"]
    );
}

#[test]
fn then_the_panes_under_the_root_by_component_then_by_id_as_a_number() {
    let panes = vec![
        pane("terminal_10", "/bin/sh", "/srv", "a"),
        pane("terminal_9", "/bin/sh", "/home/r/projectx", "b"),
        pane("terminal_2", "/bin/sh", "/srv", "c"),
        pane("terminal_11", "/bin/sh", "/home/r/project/sub", "d"),
        pane("terminal_12", "/bin/sh", "/home/r/project", "e"),
    ];
    assert_eq!(
        ordered(panes, "/home/r/project"),
        [
            "terminal_11",
            "terminal_12",
            "terminal_2",
            "terminal_9",
            "terminal_10"
        ]
    );
}

#[test]
fn an_agent_under_the_root_comes_before_an_agent_elsewhere() {
    let panes = vec![
        pane("terminal_1", "claude", "/srv", "a"),
        pane("terminal_5", "claude", "/home/r/project", "b"),
        pane("terminal_0", "/bin/sh", "/home/r/project", "c"),
    ];
    assert_eq!(
        ordered(panes, "/home/r/project"),
        ["terminal_5", "terminal_1", "terminal_0"]
    );
}

// Criterion 3: the rows of the document.

#[test]
fn the_first_row_says_how_to_pair_and_each_pane_has_a_row_with_its_id_command_and_title() {
    let panes = vec![
        pane("terminal_2", "claude", "/srv/a", "✳ Review"),
        pane("terminal_0", "/bin/sh", "/srv/b", "shell"),
    ];
    let lines = rows(&panes, None, None);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(
        lines[0].contains("user.send_pane tool=zellij pane="),
        "{lines:?}"
    );
    for (line, words) in lines[1..].iter().zip([
        ["terminal_2", "claude", "✳ Review"],
        ["terminal_0", "/bin/sh", "shell"],
    ]) {
        assert!(line.starts_with(words[0]), "{line:?}");
        for word in words {
            assert!(line.contains(word), "{word:?} not in {line:?}");
        }
    }
    assert_eq!(rows(&[], None, None).len(), 1);
}

#[test]
fn a_directory_under_the_home_directory_is_shown_relative_to_it() {
    let panes = vec![
        pane("terminal_1", "claude", "/home/r/devel/project", "a"),
        pane("terminal_2", "claude", "/srv/data", "b"),
    ];
    let lines = rows(&panes, None, Some(Path::new("/home/r")));
    assert!(lines[1].contains("devel/project"), "{lines:?}");
    assert!(!lines[1].contains("/home/r/devel"), "{lines:?}");
    assert!(lines[2].contains("/srv/data"), "{lines:?}");
}

#[test]
fn the_paired_pane_s_row_is_marked_and_no_other_changes() {
    let panes = vec![
        pane("terminal_1", "claude", "/srv", "a"),
        pane("terminal_2", "claude", "/srv", "b"),
    ];
    let plain = rows(&panes, None, None);
    let marked = rows(&panes, Some("terminal_2"), None);
    assert_eq!(plain[1], marked[1]);
    assert_ne!(plain[2], marked[2]);
    assert!(marked[2].starts_with("terminal_2"), "{marked:?}");
}

// Criteria 5 to 7: the check before a pairing and a send.

fn listed() -> Vec<Pane> {
    vec![
        pane("terminal_2", "claude --resume", "/srv", "a"),
        pane("terminal_4", "/bin/bash", "/srv", "b"),
    ]
}

#[test]
fn find_takes_terminal_n_or_n_and_nothing_else() {
    let panes = listed();
    assert_eq!(find(&panes, "terminal_2"), Some(&panes[0]));
    assert_eq!(find(&panes, "2"), Some(&panes[0]));
    assert_eq!(find(&panes, "plugin_2"), None);
    assert_eq!(find(&panes, "terminal_9"), None);
}

#[test]
fn a_listed_pane_running_the_recorded_command_is_ready() {
    assert_eq!(
        check(&listed(), "terminal_2", Some("claude --resume")),
        Verdict::Ready
    );
    assert_eq!(
        check(&listed(), "2", Some("claude --resume")),
        Verdict::Ready
    );
}

#[test]
fn a_pane_not_listed_is_gone() {
    assert_eq!(
        check(&listed(), "terminal_9", Some("claude")),
        Verdict::Gone
    );
    assert_eq!(check(&listed(), "terminal_9", None), Verdict::Gone);
    assert_eq!(check(&listed(), "plugin_2", None), Verdict::Gone);
}

#[test]
fn a_pane_running_another_command_has_changed_and_says_both() {
    assert_eq!(
        check(&listed(), "terminal_2", Some("claude")),
        Verdict::Changed {
            recorded: "claude".to_owned(),
            now: "claude --resume".to_owned(),
        }
    );
}

#[test]
fn with_no_recorded_command_a_listed_pane_is_ready_whatever_it_runs() {
    assert_eq!(check(&listed(), "terminal_4", None), Verdict::Ready);
    assert_eq!(check(&listed(), "4", None), Verdict::Ready);
}

// Mutation survivors of ext 3: a pane id of digits only, and the rows
// of a pane in the home directory itself.

#[test]
fn a_pane_id_with_a_non_digit_is_no_pane_and_names_none() {
    let list = json!([entry(5, "claude", "/srv", "a", "t")]);
    let mut odd = list.clone();
    odd[0]["id"] = json!("+5");
    assert_eq!(parse_zellij(odd.to_string().as_bytes(), None), Ok(vec![]));
    odd[0]["id"] = json!("5");
    assert_eq!(
        parse_zellij(odd.to_string().as_bytes(), None)
            .unwrap()
            .len(),
        1,
        "digits in a string are an id"
    );
    let panes = parse_zellij(list.to_string().as_bytes(), Some("+5")).unwrap();
    assert_eq!(panes.len(), 1, "`+5` is not the viewer's pane 5");
    assert!(find(&panes, "+5").is_none());
    assert!(find(&panes, "terminal_+5").is_none());
    assert!(find(&panes, "5").is_some());
}

#[test]
fn a_pane_in_the_home_directory_itself_is_shown_as_a_tilde_and_a_subdirectory_below_it() {
    let panes = vec![
        pane("terminal_1", "claude", "/home/r", "a"),
        pane("terminal_2", "claude", "/home/r/devel", "b"),
    ];
    let lines = rows(&panes, None, Some(Path::new("/home/r")));
    assert_eq!(lines[1], "terminal_1  claude  ~  a");
    assert_eq!(lines[2], "terminal_2  claude  ~/devel  b");
}

#[test]
fn only_the_paired_pane_gets_the_mark_in_its_row() {
    let panes = vec![
        pane("terminal_1", "claude", "/srv", "a"),
        pane("terminal_2", "claude", "/srv", "b"),
    ];
    let lines = rows(&panes, Some("terminal_1"), None);
    assert_eq!(lines[1], "terminal_1 (paired)  claude  /srv  a");
    assert_eq!(lines[2], "terminal_2  claude  /srv  b");
}
