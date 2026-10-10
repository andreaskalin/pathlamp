//! `help.open` through the dispatcher: the generated `help` document
//! (`docs/decisions.md`, P43).

use codeless_command::code;
use codeless_core::Session;
use codeless_core::help::summary;
use serde_json::{Value, json};

const HELP: &str = "help:keys";

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn bind(session: &mut Session, context: &str, keys: &str, command: &str) {
    call(
        session,
        "keys.bind",
        json!({"context": context, "keys": keys, "command": command}),
    );
}

fn text(session: &mut Session) -> String {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The names of the document's headings, in order.
fn headings(session: &mut Session) -> Vec<String> {
    call(session, "doc.outline", json!({}))["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap().to_owned())
        .collect()
}

/// Every span of `kind` under `blocks`, as its text.
fn spans(blocks: &Value, kind: &str, out: &mut Vec<String>) {
    fn of_spans(spans: &Value, kind: &str, out: &mut Vec<String>) {
        for span in spans.as_array().into_iter().flatten() {
            if span["kind"] == kind {
                out.push(span["text"].as_str().unwrap_or_default().to_owned());
            }
            of_spans(&span["children"], kind, out);
        }
    }
    for block in blocks.as_array().into_iter().flatten() {
        of_spans(&block["spans"], kind, out);
        spans(&block["children"], kind, out);
    }
}

fn code_spans(session: &mut Session) -> Vec<String> {
    let blocks = call(session, "doc.blocks", json!({}))["blocks"].clone();
    let mut out = Vec::new();
    spans(&blocks, "code", &mut out);
    out
}

/// The item of the help's text that holds `command` as a code span.
fn line_of(text: &str, command: &str) -> String {
    let needle = format!(" - `{command}` - ");
    text.lines()
        .find(|l| l.contains(&needle))
        .unwrap_or_else(|| panic!("no line holds {needle}:\n{text}"))
        .to_owned()
}

#[test]
fn opening_the_help_again_gives_it_a_new_revision() {
    let mut session = Session::new();
    let first = call(&mut session, "help.open", json!({}));
    let second = call(&mut session, "help.open", json!({}));
    let third = call(&mut session, "help.open", json!({}));
    let revision = |info: &serde_json::Value| info["revision"].as_u64().unwrap();
    assert_eq!(revision(&second), revision(&first) + 1);
    assert_eq!(revision(&third), revision(&first) + 2);
}

#[test]
fn help_open_makes_the_help_document_current_and_returns_its_info() {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture("markdown/prompt.md")}),
    );
    let info = call(&mut session, "help.open", json!({}));
    assert_eq!(info["path"], HELP);
    assert_eq!(info["kind"], "help");
    assert!(info["blocks"].as_u64().unwrap() > 0, "{info}");
    assert_eq!(call(&mut session, "doc.info", json!({})), info);
    assert_eq!(
        call(&mut session, "doc.info", json!({ "path": HELP })),
        info
    );
    let session_info = call(&mut session, "session.info", json!({}));
    assert_eq!(session_info["current"], HELP);
    assert_eq!(session_info["location"]["path"], HELP);
    assert_eq!(session_info["location"]["pos"]["line"], 1);
}

#[test]
fn going_back_from_help_returns_to_the_line_and_top_left_and_forward_reopens_it() {
    let mut session = Session::new();
    let file = fixture("markdown/prompt.md");
    call(&mut session, "doc.open", json!({ "path": file }));
    call(
        &mut session,
        "nav.update",
        json!({"line": 30, "top_line": 25}),
    );
    call(&mut session, "help.open", json!({}));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], file.as_str());
    assert_eq!(back["pos"]["line"], 30);
    assert_eq!(back["view"]["top_line"], 25);
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(forward["path"], HELP);
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "help");
}

#[test]
fn opening_help_twice_keeps_one_document_and_reads_the_bindings_again() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    assert!(!text(&mut session).contains("`config.get name=view.wrap`"));
    bind(&mut session, "document", "z", "config.get name=view.wrap");
    call(&mut session, "help.open", json!({}));
    assert!(line_of(&text(&mut session), "config.get name=view.wrap").contains("`z`"));
    let open = call(&mut session, "doc.list", json!({}));
    let helps = open["documents"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["kind"] == "help")
        .count();
    assert_eq!(helps, 1);
}

#[test]
fn the_help_is_markdown_with_a_heading_per_context_document_first() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let headings = headings(&mut session);
    assert_eq!(
        headings[1..],
        [
            "document", "toc", "dir", "results", "prompt", "hints", "select", "help"
        ]
    );
    let blocks = call(&mut session, "doc.blocks", json!({}))["blocks"].clone();
    assert_eq!(blocks[0]["kind"], "heading");
    assert!(
        blocks
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["kind"] == "list"),
        "the entries are list items, which wrap"
    );
    assert!(
        !blocks
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["kind"] == "table"),
        "no table: a table would need sideways scrolling"
    );
}

#[test]
fn the_requested_context_comes_first_then_the_others() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"context": "toc"}));
    assert_eq!(
        headings(&mut session)[1..],
        [
            "toc", "document", "dir", "results", "prompt", "hints", "select", "help"
        ]
    );
}

#[test]
fn every_binding_of_every_context_is_listed_with_keys_command_origin_and_summary() {
    let mut session = Session::new();
    let described: Vec<(String, String)> = call(&mut session, "rpc.discover", json!({}))["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["name"].as_str().unwrap().to_owned(),
                m["description"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let contexts = [
        "document", "toc", "dir", "results", "prompt", "hints", "select", "help",
    ];
    let mut bindings = Vec::new();
    for context in contexts {
        let listed = call(
            &mut session,
            "keys.effective",
            json!({ "context": context }),
        );
        for b in listed["bindings"].as_array().unwrap() {
            if b["context"] == context {
                bindings.push(b.clone());
            }
        }
    }
    assert!(bindings.len() > 40, "the shipped keymap is not tiny");
    call(&mut session, "help.open", json!({}));
    let text = text(&mut session);
    let mut section = "";
    let mut sections: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            section = name;
            sections.push((name, Vec::new()));
        } else if !section.is_empty() {
            sections.last_mut().unwrap().1.push(line);
        }
    }
    for b in &bindings {
        let (context, keys, command, origin) = (
            b["context"].as_str().unwrap(),
            b["keys"].as_str().unwrap(),
            b["command"].as_str().unwrap(),
            b["origin"].as_str().unwrap(),
        );
        let lines = &sections
            .iter()
            .find(|(name, _)| *name == context)
            .unwrap()
            .1;
        let line = lines
            .iter()
            .find(|l| l.contains(&format!(" - `{command}` - ")))
            .unwrap_or_else(|| panic!("{context}: no line for `{command}`"));
        assert!(line.contains(&format!("`{keys}`")), "{keys}: {line}");
        assert!(line.contains(origin), "{origin}: {line}");
        let name = command.split_whitespace().next().unwrap();
        if let Some((_, description)) = described.iter().find(|(n, _)| n == name) {
            assert!(line.contains(&summary(description)), "{name}: {line}");
        }
    }
}

#[test]
fn a_bound_command_nobody_registered_is_listed_as_undescribed() {
    let mut session = Session::new();
    bind(&mut session, "document", "z", "no.such_command a=1");
    call(&mut session, "help.open", json!({}));
    let line = line_of(&text(&mut session), "no.such_command a=1");
    assert!(line.contains("`z`"), "{line}");
    assert!(line.contains(codeless_core::help::NO_DESCRIPTION), "{line}");
}

#[test]
fn columns_is_validated_and_accepted_from_one_to_four() {
    let mut session = Session::new();
    for columns in [1, 3, 4] {
        let info = call(&mut session, "help.open", json!({ "columns": columns }));
        assert_eq!(info["kind"], "help", "columns={columns}");
    }
    for columns in [json!(0), json!(5), json!(-1), json!("two")] {
        let error = session
            .dispatch("help.open", json!({ "columns": columns }))
            .unwrap_err();
        assert_eq!(error.code(), code::INVALID_PARAMS, "columns={columns}");
    }
}

#[test]
fn a_bad_columns_changes_nothing() {
    let mut session = Session::new();
    session
        .dispatch("help.open", json!({ "columns": 5 }))
        .unwrap_err();
    assert_eq!(
        session.dispatch("doc.info", json!({})).unwrap_err().code(),
        code::NOT_FOUND
    );
}

#[test]
fn an_unknown_context_is_invalid_params() {
    let mut session = Session::new();
    let error = session
        .dispatch("help.open", json!({"context": "sidebar"}))
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "keys.unknown_context");
}

#[test]
fn markdown_significant_characters_in_keys_and_commands_show_literally() {
    let mut session = Session::new();
    let keys = ["*", "_", "`", "[", "<", "|", "\\", "* _", "` `"];
    for (i, key) in keys.iter().enumerate() {
        bind(
            &mut session,
            "document",
            key,
            &format!("config.get name=k{i}"),
        );
    }
    let commands = [
        "config.get name=*a*_b_[c](d)<e>|f|",
        "config.get name=`tick` ``two``",
        "`config.get name=edge`",
        "config.get name=**bold** # not a heading",
    ];
    for (i, command) in commands.iter().enumerate() {
        bind(&mut session, "document", &format!("f{}", i + 2), command);
    }
    call(&mut session, "help.open", json!({}));
    let code = code_spans(&mut session);
    for key in keys {
        assert!(code.iter().any(|c| c == key), "key {key:?} in {code:?}");
    }
    for command in commands {
        assert!(code.iter().any(|c| c == command), "{command:?} in {code:?}");
    }
    let blocks = call(&mut session, "doc.blocks", json!({}))["blocks"].clone();
    for kind in ["emphasis", "strong", "link", "image"] {
        let mut found = Vec::new();
        spans(&blocks, kind, &mut found);
        assert_eq!(found, Vec::<String>::new(), "{kind}");
    }
    // The command string is in the text as written, so a search finds it.
    assert!(text(&mut session).contains(commands[0]));
}

#[test]
fn control_characters_of_a_user_binding_never_reach_the_help_text() {
    let mut session = Session::new();
    bind(
        &mut session,
        "document",
        "z",
        "config.get name=a\u{1b}[31mred\nline\u{202e}two\u{7}",
    );
    call(&mut session, "help.open", json!({}));
    let raw = call(&mut session, "doc.blocks", json!({}))["blocks"].to_string();
    let listed = text(&mut session);
    for text in [raw.as_str(), listed.as_str()] {
        for bad in ['\u{1b}', '\u{202e}', '\u{7}', '\u{9b}'] {
            assert!(!text.contains(bad), "{bad:?}");
        }
    }
    let code = code_spans(&mut session);
    let shown = code
        .iter()
        .find(|c| c.starts_with("config.get name=a"))
        .unwrap();
    assert!(
        shown.ends_with("two\u{fffd}"),
        "one entry, one line: {shown:?}"
    );
    assert_eq!(
        headings(&mut session).len(),
        9,
        "a newline in a command string starts no block"
    );
}

#[test]
fn the_breadcrumbs_of_the_help_name_the_context_the_cursor_is_in() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let line = text(&mut session)
        .lines()
        .position(|l| l == "## toc")
        .unwrap()
        + 3;
    call(&mut session, "nav.update", json!({ "line": line }));
    let crumbs = call(&mut session, "nav.breadcrumbs", json!({}));
    let trail: Vec<&str> = crumbs["heading_trail"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap())
        .collect();
    assert_eq!(trail, ["Keys", "toc"]);
}
