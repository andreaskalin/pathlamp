//! `keys.effective`, `keys.bind`, `keys.unbind`, `keys.profile` and
//! `keys.lint`,
//! through `Session::dispatch`.

use pathlamp_command::code;
use pathlamp_core::Session;
use serde_json::{Value, json};

fn effective(session: &mut Session, context: &str) -> Vec<(String, String, String, String)> {
    let result = session
        .dispatch("keys.effective", json!({ "context": context }))
        .unwrap();
    result["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            let s = |k: &str| b[k].as_str().unwrap().to_string();
            (s("keys"), s("command"), s("origin"), s("context"))
        })
        .collect()
}

fn find(
    bindings: &[(String, String, String, String)],
    keys: &str,
) -> Option<(String, String, String)> {
    bindings
        .iter()
        .find(|b| b.0 == keys)
        .map(|b| (b.1.clone(), b.2.clone(), b.3.clone()))
}

fn dispatch(session: &mut Session, method: &str, params: Value) -> Value {
    session.dispatch(method, params).unwrap()
}

#[test]
fn a_base_only_binding_is_listed_with_origin_base() {
    let mut session = Session::new();
    let bindings = effective(&mut session, "document");
    assert_eq!(
        find(&bindings, "pgdn"),
        Some((
            "view.scroll unit=page".into(),
            "base".into(),
            "document".into()
        ))
    );
}

#[test]
fn the_default_profile_is_vi_and_omitted_context_means_document() {
    let mut session = Session::new();
    let all = dispatch(&mut session, "keys.effective", json!({}));
    let with = dispatch(
        &mut session,
        "keys.effective",
        json!({"context": "document"}),
    );
    assert_eq!(all, with);
    let bindings = effective(&mut session, "document");
    assert_eq!(find(&bindings, "j").unwrap().1, "profile:vi");
}

#[test]
fn a_user_binding_overrides_base_and_is_reported_as_user() {
    let mut session = Session::new();
    let result = dispatch(
        &mut session,
        "keys.bind",
        json!({"context": "document", "keys": "pgdn", "command": "view.goto target=bottom"}),
    );
    assert_eq!(result, json!({}));
    let bindings = effective(&mut session, "document");
    assert_eq!(
        find(&bindings, "pgdn"),
        Some((
            "view.goto target=bottom".into(),
            "user".into(),
            "document".into()
        ))
    );
}

#[test]
fn unbind_makes_a_base_key_absent_not_reset() {
    let mut session = Session::new();
    let result = dispatch(
        &mut session,
        "keys.unbind",
        json!({"context": "document", "keys": "pgdn"}),
    );
    assert_eq!(result, json!({}));
    assert_eq!(find(&effective(&mut session, "document"), "pgdn"), None);
}

#[test]
fn unbind_removes_a_user_binding_and_reveals_the_lower_layer() {
    let mut session = Session::new();
    let params = json!({"context": "document", "keys": "pgdn"});
    dispatch(
        &mut session,
        "keys.bind",
        json!({"context": "document", "keys": "pgdn", "command": "x.y"}),
    );
    dispatch(&mut session, "keys.unbind", params);
    assert_eq!(
        find(&effective(&mut session, "document"), "pgdn")
            .unwrap()
            .1,
        "base"
    );
}

#[test]
fn profile_swaps_the_profile_layer_for_every_context() {
    let mut session = Session::new();
    let before = effective(&mut session, "document");
    assert!(find(&before, "ctrl-v").is_none());
    let result = dispatch(&mut session, "keys.profile", json!({"name": "emacs"}));
    assert_eq!(result, json!({}));
    let after = effective(&mut session, "document");
    assert_eq!(find(&after, "ctrl-v").unwrap().1, "profile:emacs");
    assert!(find(&after, "b").is_none());
    // Base bindings stay, the user layer survives a profile swap.
    assert_eq!(find(&after, "pgdn").unwrap().1, "base");
    dispatch(
        &mut session,
        "keys.bind",
        json!({"context": "document", "keys": "z", "command": "a.b"}),
    );
    dispatch(&mut session, "keys.profile", json!({"name": "less"}));
    assert_eq!(
        find(&effective(&mut session, "document"), "z").unwrap().1,
        "user"
    );
}

#[test]
fn a_falling_through_context_reports_document_bindings_with_their_context() {
    let mut session = Session::new();
    let toc = effective(&mut session, "toc");
    assert_eq!(find(&toc, "pgdn").unwrap().2, "document");
    // The vi profile gives dir the pane prompts `f` and `/`, the
    // directory commands and `esc` back to the document; the rest is
    // document's.
    let dir = effective(&mut session, "dir");
    assert_eq!(find(&dir, "pgdn").unwrap().2, "document");
    assert!(
        dir.iter().all(|b| b.3 == "document"
            || matches!(
                b.0.as_str(),
                "f" | "/" | "enter" | "l" | "right" | "backspace" | "ctrl-h" | "h" | "left" | "esc"
            )),
        "{dir:?}"
    );
    // The prompt does not fall through: it has its line editing, and
    // accepting, aborting and completing the line.
    let prompt = effective(&mut session, "prompt");
    assert!(!prompt.is_empty());
    assert!(
        prompt
            .iter()
            .all(|b| b.1.starts_with("prompt.") && b.3 == "prompt"),
        "{prompt:?}"
    );
}

#[test]
fn dir_binds_enter_and_backspace_to_the_directory_commands_in_every_profile() {
    for profile in ["vi", "emacs", "less"] {
        let mut session = Session::new();
        dispatch(&mut session, "keys.profile", json!({"name": profile}));
        let dir = effective(&mut session, "dir");
        for (keys, command) in [
            ("enter", "dir.enter"),
            ("backspace", "dir.up"),
            ("ctrl-h", "dir.up"),
        ] {
            let (found, _, from) = find(&dir, keys).unwrap_or_else(|| panic!("{profile} {keys}"));
            assert_eq!(
                (found.as_str(), from.as_str()),
                (command, "dir"),
                "{profile}"
            );
        }
    }
}

#[test]
fn malformed_notation_is_invalid_params_and_changes_nothing() {
    let mut session = Session::new();
    let before = effective(&mut session, "document");
    for keys in ["", "Ctrl-O", "ctrl-", "gg-", "nope-x"] {
        let err = session
            .dispatch(
                "keys.bind",
                json!({"context": "document", "keys": keys, "command": "a.b"}),
            )
            .unwrap_err();
        assert_eq!(err.code(), code::INVALID_PARAMS, "{keys:?}");
        assert_eq!(err.kind(), "keys.invalid_notation", "{keys:?}");
        let err = session
            .dispatch("keys.unbind", json!({"context": "document", "keys": keys}))
            .unwrap_err();
        assert_eq!(err.kind(), "keys.invalid_notation", "{keys:?}");
    }
    assert_eq!(effective(&mut session, "document"), before);
}

#[test]
fn unknown_context_and_profile_are_invalid_params_with_a_kind() {
    let mut session = Session::new();
    for (method, params, kind) in [
        (
            "keys.effective",
            json!({"context": "nope"}),
            "keys.unknown_context",
        ),
        (
            "keys.bind",
            json!({"context": "nope", "keys": "j", "command": "a.b"}),
            "keys.unknown_context",
        ),
        (
            "keys.unbind",
            json!({"context": "nope", "keys": "j"}),
            "keys.unknown_context",
        ),
        (
            "keys.profile",
            json!({"name": "nano"}),
            "keys.unknown_profile",
        ),
    ] {
        let err = session.dispatch(method, params).unwrap_err();
        assert_eq!(err.code(), code::INVALID_PARAMS, "{method}");
        assert_eq!(err.kind(), kind, "{method}");
    }
    let bindings = effective(&mut session, "document");
    assert_eq!(find(&bindings, "j").unwrap().1, "profile:vi");
}

#[test]
fn every_shipped_layer_uses_only_safe_keys_in_base() {
    let mut session = Session::new();
    dispatch(&mut session, "keys.profile", json!({"name": "less"}));
    for context in ["document", "dir", "toc", "results"] {
        for (keys, _, origin, _) in effective(&mut session, context) {
            if origin == "base" {
                assert!(!keys.contains("ctrl-") && !keys.contains("alt-"), "{keys}");
            }
        }
    }
}

#[test]
fn ctrl_z_suspends_in_every_shipped_profile() {
    let mut session = Session::new();
    for profile in ["vi", "emacs", "less"] {
        dispatch(&mut session, "keys.profile", json!({ "name": profile }));
        let bindings = effective(&mut session, "document");
        let (command, origin, _) = find(&bindings, "ctrl-z").unwrap_or_else(|| panic!("{profile}"));
        assert_eq!(command, "term.suspend", "{profile}");
        assert_eq!(origin, format!("profile:{profile}"));
    }
}

#[test]
fn ctrl_l_redraws_in_every_shipped_profile_and_is_not_in_base() {
    let mut session = Session::new();
    for profile in ["vi", "emacs", "less"] {
        dispatch(&mut session, "keys.profile", json!({ "name": profile }));
        let bindings = effective(&mut session, "document");
        let (command, origin, _) = find(&bindings, "ctrl-l").unwrap_or_else(|| panic!("{profile}"));
        assert_eq!(command, "view.redraw", "{profile}");
        assert_eq!(origin, format!("profile:{profile}"));
    }
}

#[test]
fn the_less_profile_binds_g_to_line_1_so_a_count_goes_to_that_line() {
    let mut session = Session::new();
    dispatch(&mut session, "keys.profile", json!({"name": "less"}));
    let bindings = effective(&mut session, "document");
    assert_eq!(
        find(&bindings, "g").unwrap().0,
        "view.goto target=line value=1"
    );
}

#[test]
fn the_base_layer_binds_the_safe_core_with_origin_base_in_every_profile() {
    let expected = [
        ("down", "view.scroll unit=line"),
        ("up", "view.scroll unit=line count=-1"),
        ("pgdn", "view.scroll unit=page"),
        ("pgup", "view.scroll unit=page count=-1"),
        ("home", "view.goto target=top"),
        ("end", "view.goto target=bottom"),
        ("left", "nav.back"),
        ("right", "nav.forward"),
        ("q", "session.close"),
        ("f1", "help.open"),
    ];
    let mut session = Session::new();
    for profile in [None, Some("emacs"), Some("less"), Some("vi")] {
        if let Some(name) = profile {
            dispatch(&mut session, "keys.profile", json!({"name": name}));
        }
        let bindings = effective(&mut session, "document");
        for (keys, command) in expected {
            let (bound, origin, _) = find(&bindings, keys)
                .unwrap_or_else(|| panic!("{keys} is not bound with {profile:?}"));
            assert_eq!(origin, "base", "{keys} with {profile:?}");
            assert_eq!(bound, command, "{keys} with {profile:?}");
        }
    }
}

#[test]
fn vi_rows_are_tagged_profile_vi_and_inherited_rows_base() {
    let mut session = Session::new();
    dispatch(&mut session, "keys.profile", json!({"name": "vi"}));
    let bindings = effective(&mut session, "document");
    let vi = [
        ("j", "view.scroll unit=line"),
        ("g g", "view.goto target=line value=1"),
        ("G", "view.goto target=line"),
        ("tab", "view.goto target=link direction=next"),
        ("F", "view.goto target=link direction=prev"),
        ("shift-tab", "view.goto target=link direction=prev"),
        ("f", "hints.show"),
        ("L", "nav.forward"),
        ("ctrl-z", "term.suspend"),
        (":", "prompt.open kind=command"),
        ("g ?", "help.open"),
    ];
    for (keys, command) in vi {
        let (bound, origin, _) = find(&bindings, keys).unwrap_or_else(|| panic!("{keys}"));
        assert_eq!((bound.as_str(), origin.as_str()), (command, "profile:vi"));
    }
    for keys in ["f1", "down", "pgdn", "home", "q"] {
        assert_eq!(find(&bindings, keys).unwrap().1, "base", "{keys}");
    }
    assert!(
        bindings
            .iter()
            .all(|b| b.2 == "base" || b.2 == "profile:vi"),
        "{bindings:?}"
    );
    for context in ["toc", "dir", "results"] {
        let pane = effective(&mut session, context);
        let (cmd, origin, from) = find(&pane, "/").unwrap();
        assert_eq!(
            (cmd.as_str(), origin.as_str(), from.as_str()),
            ("prompt.open kind=find", "profile:vi", context)
        );
        assert_eq!(find(&pane, "f").unwrap().0, "prompt.open kind=filter");
    }
    let select = effective(&mut session, "select");
    assert_eq!(find(&select, "y").unwrap().0, "sel.yank target=selection");
}

#[test]
fn no_unmodified_key_suspends_in_vi() {
    let mut session = Session::new();
    dispatch(&mut session, "keys.profile", json!({"name": "vi"}));
    for context in [
        "document", "toc", "dir", "results", "prompt", "hints", "select",
    ] {
        for (keys, command, _, _) in effective(&mut session, context) {
            if command == "term.suspend" {
                assert_eq!(keys, "ctrl-z", "{context}");
            }
        }
    }
}

#[test]
fn emacs_rows_are_tagged_profile_emacs_and_inherited_rows_base() {
    let mut session = Session::new();
    dispatch(&mut session, "keys.profile", json!({"name": "emacs"}));
    let bindings = effective(&mut session, "document");
    let emacs = [
        ("ctrl-n", "view.scroll unit=line"),
        ("d", "view.scroll unit=half_page"),
        ("backspace", "view.scroll unit=page count=-1"),
        ("]", "view.goto target=heading direction=next"),
        ("alt-n", "view.goto target=heading direction=next"),
        ("<", "view.goto target=top"),
        ("G", "view.goto target=line"),
        ("alt-g g", "view.goto target=line"),
        ("tab", "view.goto target=link direction=next"),
        ("F", "view.goto target=link direction=prev"),
        ("shift-tab", "view.goto target=link direction=prev"),
        ("n", "search.next"),
        ("o", "hints.show"),
        ("l", "nav.back"),
        ("L", "nav.forward"),
        ("t", "pane.toggle name=toc"),
        ("ctrl-x o", "pane.focus direction=next"),
        ("H", "pane.toggle name=history"),
        ("v", "view.column enabled=true"),
        ("c", "sel.yank target=location"),
        (":", "prompt.open kind=command"),
        ("alt-x", "prompt.open kind=command"),
        ("ctrl-z", "term.suspend"),
        ("r", "view.redraw"),
    ];
    for (keys, command) in emacs {
        let (bound, origin, _) = find(&bindings, keys).unwrap_or_else(|| panic!("{keys}"));
        assert_eq!(
            (bound.as_str(), origin.as_str()),
            (command, "profile:emacs"),
            "{keys}"
        );
    }
    for keys in ["f1", "down", "pgdn", "home", "q"] {
        assert_eq!(find(&bindings, keys).unwrap().1, "base", "{keys}");
    }
    for keys in ["ctrl-s", "g", "ctrl-space"] {
        assert!(find(&bindings, keys).is_none(), "{keys}");
    }
    assert!(
        bindings
            .iter()
            .all(|b| b.2 == "base" || b.2 == "profile:emacs"),
        "{bindings:?}"
    );
    for context in ["toc", "dir", "results"] {
        let pane = effective(&mut session, context);
        let (cmd, origin, from) = find(&pane, "/").unwrap();
        assert_eq!(
            (cmd.as_str(), origin.as_str(), from.as_str()),
            ("prompt.open kind=find", "profile:emacs", context)
        );
        assert_eq!(find(&pane, "f").unwrap().0, "prompt.open kind=filter");
    }
    let select = effective(&mut session, "select");
    assert_eq!(find(&select, "y").unwrap().0, "sel.yank target=selection");
}

#[test]
fn no_emacs_binding_starts_with_ctrl_c_or_ctrl_h_and_no_unmodified_key_suspends() {
    let mut session = Session::new();
    dispatch(&mut session, "keys.profile", json!({"name": "emacs"}));
    for context in [
        "document", "toc", "dir", "results", "prompt", "hints", "select",
    ] {
        for (keys, command, _, _) in effective(&mut session, context) {
            assert!(
                !keys.starts_with("ctrl-c") && !keys.starts_with("ctrl-h "),
                "{keys}"
            );
            if command == "term.suspend" {
                assert_eq!(keys, "ctrl-z", "{context}");
            }
        }
    }
}

#[test]
fn less_rows_are_tagged_profile_less_and_inherited_rows_base() {
    let mut session = Session::new();
    dispatch(&mut session, "keys.profile", json!({"name": "less"}));
    let bindings = effective(&mut session, "document");
    let less = [
        ("enter", "view.scroll unit=line"),
        ("y", "view.scroll unit=line count=-1"),
        ("f", "view.scroll unit=page"),
        ("ctrl-b", "view.scroll unit=page count=-1"),
        ("g", "view.goto target=line value=1"),
        ("G", "view.goto target=line"),
        ("p", "view.goto target=percent"),
        ("&", "prompt.open kind=lines"),
        ("m <char>", "mark.set name={char}"),
        ("' <char>", "mark.jump name={char}"),
        ("esc u", "search.clear"),
        (":", "prompt.open kind=command"),
        ("h", "help.open"),
        ("H", "help.open"),
        ("r", "view.redraw"),
        ("ctrl-z", "term.suspend"),
    ];
    for (keys, command) in less {
        let (bound, origin, _) = find(&bindings, keys).unwrap_or_else(|| panic!("{keys}"));
        assert_eq!(
            (bound.as_str(), origin.as_str()),
            (command, "profile:less"),
            "{keys}"
        );
    }
    for keys in ["f1", "down", "pgdn", "q"] {
        assert_eq!(find(&bindings, keys).unwrap().1, "base", "{keys}");
    }
    assert_eq!(find(&bindings, "v").unwrap().0, "user.open_editor");
    assert!(find(&bindings, "z").is_none());
    assert!(
        bindings
            .iter()
            .all(|b| b.2 == "base" || b.2 == "profile:less"),
        "{bindings:?}"
    );
}

#[test]
fn keys_lint_passes_the_shipped_profiles_and_lists_the_intercepted_chords() {
    let mut session = Session::new();
    let all = dispatch(&mut session, "keys.lint", json!({}));
    assert_eq!(all["errors"], json!([]));
    let info = all["info"].as_array().unwrap();
    assert!(info.iter().any(|p| p["profile"] == "vi"
        && p["context"] == "document"
        && p["problem"].as_str().unwrap().contains("`ctrl-o`")));
    let one = dispatch(&mut session, "keys.lint", json!({"profiles": ["emacs"]}));
    assert_eq!(one["errors"], json!([]));
    assert!(
        one["info"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["profile"] == "emacs")
    );
}

#[test]
fn keys_lint_refuses_an_unknown_profile() {
    let mut session = Session::new();
    let error = session
        .dispatch("keys.lint", json!({"profiles": ["nano"]}))
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "keys.unknown_profile");
}

fn cheat_sheet(session: &mut Session, params: Value) -> String {
    let mut params = params;
    params["format"] = json!("markdown");
    let result = dispatch(session, "keys.effective", params);
    assert!(result.get("bindings").is_none());
    result["markdown"].as_str().unwrap().to_string()
}

#[test]
fn markdown_has_a_heading_and_a_table_for_the_context() {
    let mut session = Session::new();
    let md = cheat_sheet(&mut session, json!({"context": "document"}));
    assert!(md.contains("## document\n"), "{md}");
    assert!(md.contains("| Keys | Command | Origin |"), "{md}");
    assert!(
        md.contains("`pgdn`, `space` | `view.scroll unit=page` |"),
        "{md}"
    );
}

#[test]
fn markdown_collapses_aliases_of_a_command_onto_one_row() {
    let mut session = Session::new();
    let md = cheat_sheet(&mut session, json!({"context": "document"}));
    let rows: Vec<&str> = md
        .lines()
        .filter(|l| l.contains("| `nav.back` |"))
        .collect();
    assert_eq!(rows.len(), 1, "{md}");
    assert!(rows[0].starts_with("| `H`, `ctrl-o`, `left` |"), "{md}");
}

#[test]
fn markdown_omits_unbound_keys() {
    let mut session = Session::new();
    dispatch(
        &mut session,
        "keys.unbind",
        json!({"context": "document", "keys": "H"}),
    );
    let md = cheat_sheet(&mut session, json!({"context": "document"}));
    assert!(!md.contains("`H`"), "{md}");
    assert!(!md.contains("unbind"), "{md}");
    assert!(md.contains("| `ctrl-o`, `left` | `nav.back` |"), "{md}");
}

#[test]
fn markdown_follows_the_active_profile() {
    let mut session = Session::new();
    let vi = cheat_sheet(&mut session, json!({"context": "document"}));
    dispatch(&mut session, "keys.profile", json!({"name": "emacs"}));
    let emacs = cheat_sheet(&mut session, json!({"context": "document"}));
    assert_ne!(vi, emacs);
    assert!(emacs.contains("profile:emacs"), "{emacs}");
    assert!(!emacs.contains("profile:vi"), "{emacs}");
}

#[test]
fn markdown_without_a_context_has_a_section_per_context() {
    let mut session = Session::new();
    let md = cheat_sheet(&mut session, json!({}));
    for context in [
        "document", "toc", "dir", "results", "prompt", "hints", "select",
    ] {
        assert!(md.contains(&format!("## {context}\n")), "{context}: {md}");
    }
}

#[test]
fn an_unknown_format_is_rejected() {
    let mut session = Session::new();
    let error = session
        .dispatch("keys.effective", json!({"format": "html"}))
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}

fn bindings(session: &mut Session, context: &str) -> Vec<Value> {
    dispatch(session, "keys.effective", json!({ "context": context }))["bindings"]
        .as_array()
        .unwrap()
        .clone()
}

fn binding(bindings: &[Value], keys: &str) -> Value {
    bindings
        .iter()
        .find(|b| b["keys"] == keys)
        .unwrap_or_else(|| panic!("no binding for {keys}"))
        .clone()
}

#[test]
fn every_binding_of_every_profile_and_context_has_a_label_and_a_group() {
    let mut session = Session::new();
    for profile in ["vi", "emacs", "less"] {
        dispatch(&mut session, "keys.profile", json!({ "name": profile }));
        for context in [
            "document", "toc", "dir", "results", "prompt", "hints", "select",
        ] {
            for b in bindings(&mut session, context) {
                for field in ["label", "group"] {
                    let value = b[field].as_str().unwrap_or("");
                    assert!(!value.is_empty(), "{profile}/{context}: {b} has no {field}");
                }
            }
        }
    }
}

#[test]
fn a_label_is_the_tables_for_the_command_string() {
    let mut session = Session::new();
    let b = binding(&bindings(&mut session, "document"), "pgdn");
    assert_eq!(b["command"], "view.scroll unit=page");
    assert_eq!(b["label"], "page down");
    assert_eq!(b["group"], "move");
}

#[test]
fn a_user_binding_of_a_labelled_command_gets_the_label_and_any_other_gets_none() {
    let mut session = Session::new();
    dispatch(
        &mut session,
        "keys.bind",
        json!({"context": "document", "keys": "f9", "command": "search.next"}),
    );
    dispatch(
        &mut session,
        "keys.bind",
        json!({"context": "document", "keys": "f10", "command": "view.scroll unit=line count=7"}),
    );
    let all = bindings(&mut session, "document");
    let labelled = binding(&all, "f9");
    assert_eq!(labelled["origin"], "user");
    assert_eq!(labelled["label"], "next match");
    assert_eq!(labelled["group"], "search");
    let other = binding(&all, "f10");
    assert_eq!(other["origin"], "user");
    assert!(
        other.get("label").is_none() && other.get("group").is_none(),
        "{other}"
    );
}

#[test]
fn keys_lint_still_passes_with_the_label_rules() {
    let mut session = Session::new();
    let result = dispatch(&mut session, "keys.lint", json!({}));
    assert_eq!(result["errors"], json!([]));
}

#[test]
fn help_is_a_context_of_keys_bind_and_keys_effective_falling_through_to_document() {
    let mut session = Session::new();
    dispatch(
        &mut session,
        "keys.bind",
        json!({"context": "help", "keys": "z", "command": "nav.back"}),
    );
    let bindings = effective(&mut session, "help");
    assert_eq!(
        find(&bindings, "z"),
        Some(("nav.back".into(), "user".into(), "help".into()))
    );
    assert_eq!(
        find(&bindings, "pgdn"),
        Some((
            "view.scroll unit=page".into(),
            "base".into(),
            "document".into()
        ))
    );
    assert_eq!(find(&effective(&mut session, "document"), "z"), None);
}

#[test]
fn the_cursor_context_does_not_list_the_documents_bindings_its_find_keys_hide() {
    let mut session = Session::new();
    for (profile, hidden, kept) in [
        ("vi", &["f", "F", "t", "T"][..], "f <char>"),
        ("emacs", &["F", "t", "T"][..], "F <char>"),
        ("less", &["f"][..], "f <char>"),
    ] {
        dispatch(&mut session, "keys.profile", json!({ "name": profile }));
        let cursor = effective(&mut session, "cursor");
        assert_eq!(find(&cursor, kept).unwrap().2, "cursor", "{profile}");
        for key in hidden {
            assert_eq!(find(&cursor, key), None, "{profile} {key}");
        }
        let document = effective(&mut session, "document");
        for key in hidden {
            assert!(
                find(&document, key).is_some(),
                "{profile} {key} in document"
            );
        }
    }
}

#[test]
fn keys_lint_reports_the_hidden_outer_bindings_as_information_not_errors() {
    let mut session = Session::new();
    let report = dispatch(&mut session, "keys.lint", json!({}));
    assert_eq!(report["errors"], json!([]));
    let info = report["info"].as_array().unwrap();
    assert!(
        info.iter().any(|p| p["context"] == "cursor"
            && p["profile"] == "vi"
            && p["problem"].as_str().unwrap().contains("hidden")),
        "{info:?}"
    );
}

#[test]
fn equals_toggles_the_format_in_the_document_context_of_every_profile() {
    let mut session = Session::new();
    for profile in [None, Some("vi"), Some("emacs"), Some("less")] {
        if let Some(name) = profile {
            dispatch(&mut session, "keys.profile", json!({ "name": name }));
        }
        let name = profile.unwrap_or("base");
        let b = binding(&bindings(&mut session, "document"), "=");
        assert_eq!(b["command"], "view.format", "{name}");
        assert_eq!(b["context"], "document", "{name}");
        assert_eq!(b["label"], "toggle format", "{name}");
        assert_eq!(b["group"], "view", "{name}");
    }
}
