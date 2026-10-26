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

/// The text of a table cell or of spans, without its markup.
fn plain(spans: &Value) -> String {
    spans
        .as_array()
        .into_iter()
        .flatten()
        .map(|span| match span.get("children") {
            Some(children) => plain(children),
            None => span["text"].as_str().unwrap_or_default().to_owned(),
        })
        .collect()
}

/// The key sheet of the current help: the cells of its table read down
/// each pair of columns in turn, empty pairs left out, as `(key, what
/// it does)`; a block's title has no key.
fn sheet(session: &mut Session) -> Vec<(String, String)> {
    let blocks = call(session, "doc.blocks", json!({}))["blocks"].clone();
    let table = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["kind"] == "table")
        .expect("the help has a sheet")
        .clone();
    let rows = table["rows"].as_array().unwrap();
    let pairs = rows[0].as_array().unwrap().len() / 2;
    let mut out = Vec::new();
    for pair in 0..pairs {
        for row in rows {
            let (key, text) = (plain(&row[2 * pair]), plain(&row[2 * pair + 1]));
            if !(key.is_empty() && text.is_empty()) {
                out.push((key, text));
            }
        }
    }
    out
}

/// The titles of the sheet's blocks, in order.
fn titles(sheet: &[(String, String)]) -> Vec<&str> {
    sheet
        .iter()
        .filter(|(key, _)| key.is_empty())
        .map(|(_, title)| title.as_str())
        .collect()
}

/// The key the sheet shows for the row that reads `text`.
fn key_for<'a>(sheet: &'a [(String, String)], text: &str) -> Option<&'a str> {
    sheet
        .iter()
        .find(|(key, shown)| !key.is_empty() && shown == text)
        .map(|(key, _)| key.as_str())
}

/// The first line of the help.
fn title_line(session: &mut Session) -> String {
    text(session).lines().next().unwrap().to_owned()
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
            "document", "toc", "dir", "results", "prompt", "pick", "hints", "ask", "select",
            "help", "cursor"
        ]
    );
    let blocks = call(&mut session, "doc.blocks", json!({}))["blocks"].clone();
    let kinds: Vec<&str> = blocks
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds[..4],
        ["paragraph", "table", "heading", "heading"],
        "the title line, the sheet, then the reference"
    );
    assert!(
        kinds.contains(&"list"),
        "the entries of the reference are list items, which wrap"
    );
    assert_eq!(
        kinds.iter().filter(|kind| **kind == "table").count(),
        1,
        "the sheet is the only table: the reference needs no sideways scrolling"
    );
    assert_eq!(headings[0], "All keys");
}

#[test]
fn the_requested_context_comes_first_then_the_others() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"context": "toc"}));
    assert_eq!(
        headings(&mut session)[1..],
        [
            "toc", "document", "dir", "results", "prompt", "pick", "hints", "ask", "select",
            "help", "cursor"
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
        "document", "toc", "dir", "results", "prompt", "hints", "ask", "select", "help", "cursor",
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
    for kind in ["emphasis", "image"] {
        let mut found = Vec::new();
        spans(&blocks, kind, &mut found);
        assert_eq!(found, Vec::<String>::new(), "{kind}");
    }
    let links = call(&mut session, "doc.links", json!({}))["links"].clone();
    for link in links.as_array().unwrap() {
        let target = link["target"].as_str().unwrap();
        assert!(
            target.starts_with('#'),
            "only the help's own links: {target}"
        );
    }
    let mut strong = Vec::new();
    spans(&blocks, "strong", &mut strong);
    assert_eq!(strong.len(), 1, "the title line's only: {strong:?}");
    let on_the_sheet: Vec<String> = sheet(&mut session)
        .into_iter()
        .flat_map(|(key, text)| [key, text])
        .collect();
    // A command `rpc.discover` describes has its summary there.
    for shown in keys.iter().chain(&commands[2..3]) {
        assert!(
            on_the_sheet.iter().any(|cell| cell == shown),
            "{shown:?} on the sheet: {on_the_sheet:?}"
        );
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
        codeless_keymap::Context::ALL.len() + 1,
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
    assert_eq!(trail, ["All keys", "toc"]);
}

#[test]
fn the_help_starts_with_a_line_naming_the_context_the_profile_and_the_keys_to_leave() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    assert_eq!(
        title_line(&mut session),
        "**Keys: document, vi** · `q`, `f1` or `g ?`: back · `space`: all keys"
    );
}

#[test]
fn the_keys_of_the_title_line_are_the_ones_bound_in_the_help() {
    let mut session = Session::new();
    bind(&mut session, "help", "z", "nav.back");
    call(
        &mut session,
        "keys.unbind",
        json!({"context": "document", "keys": "space"}),
    );
    call(&mut session, "help.open", json!({}));
    assert_eq!(
        title_line(&mut session),
        "**Keys: document, vi** · `z`, `q` or `f1`: back · `pgdn`: all keys"
    );
}

#[test]
fn the_sheet_has_a_row_for_every_command_string_in_effect_with_its_label() {
    let mut session = Session::new();
    let listed = call(
        &mut session,
        "keys.effective",
        json!({"context": "document"}),
    );
    let mut labels: Vec<String> = listed["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["label"].as_str().expect("shipped: labelled").to_owned())
        .collect();
    labels.sort();
    labels.dedup();
    assert!(labels.len() > 40, "{}", labels.len());
    call(&mut session, "help.open", json!({}));
    let sheet = sheet(&mut session);
    assert_eq!(
        titles(&sheet),
        [
            "Move",
            "Search",
            "Links & history",
            "Panes",
            "Select",
            "View",
            "Session"
        ]
    );
    let mut shown: Vec<String> = sheet
        .iter()
        .filter(|(key, _)| !key.is_empty())
        .map(|(_, text)| text.clone())
        .collect();
    assert_eq!(
        shown[..4],
        ["line down", "line up", "page down", "page up"],
        "the order of the label table"
    );
    shown.sort();
    assert_eq!(shown, labels, "one row each, nothing cut");
    assert!(!text(&mut session).contains(codeless_core::help::sheet::MORE_BELOW));
}

#[test]
fn the_sheet_shows_the_profiles_own_key_before_an_alias() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let sheet = sheet(&mut session);
    for (label, key) in [
        ("line down", "j"),
        ("page down", "space"),
        ("half page down", "d"),
        ("back", "H"),
        ("scroll left", ","),
        ("quit", "q"),
        ("help", "f1"),
        ("top", "home"),
        ("first line", "g g"),
    ] {
        assert_eq!(key_for(&sheet, label), Some(key), "{label}");
    }
}

#[test]
fn every_number_of_columns_holds_the_same_entries_in_the_same_group_order() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"columns": 1}));
    let one = sheet(&mut session);
    assert!(one.len() > 45, "{}", one.len());
    let rows = |session: &mut Session| text(session).lines().filter(|l| l.starts_with('|')).count();
    let tall = rows(&mut session);
    for columns in [2, 3, 4] {
        call(&mut session, "help.open", json!({ "columns": columns }));
        assert_eq!(sheet(&mut session), one, "columns={columns}");
        assert!(rows(&mut session) < tall, "columns={columns}");
    }
    call(&mut session, "help.open", json!({}));
    assert_eq!(
        rows(&mut session),
        tall,
        "one column when none is asked for"
    );
}

#[test]
fn the_vi_document_sheet_keeps_every_group_and_ends_view_with_mouse_then_record_view() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"columns": 3}));
    let sheet = sheet(&mut session);
    assert_eq!(
        titles(&sheet),
        [
            "Move",
            "Search",
            "Links & history",
            "Panes",
            "Select",
            "View",
            "Session"
        ]
    );
    let view: Vec<&str> = sheet
        .iter()
        .skip_while(|(key, title)| !(key.is_empty() && title == "View"))
        .skip(1)
        .take_while(|(key, _)| !key.is_empty())
        .map(|(_, text)| text.as_str())
        .collect();
    assert_eq!(
        view,
        [
            "toggle wrap",
            "redraw",
            "line numbers",
            "mouse on/off",
            "record view"
        ]
    );
    assert_eq!(key_for(&sheet, "mouse on/off"), Some("M"));
}

#[test]
fn three_columns_of_the_vi_document_keys_are_twenty_three_lines() {
    // Header, divider and 21 rows: the 53 entries and 7 group titles
    // of the vi document keys in three columns. That is more than the
    // 22 document rows of an 80x24 screen hold under the title line and
    // a blank row; P56 and P74 allow it.
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"columns": 3}));
    let lines = text(&mut session);
    assert_eq!(lines.lines().filter(|l| l.starts_with('|')).count(), 23);
}

#[test]
fn opened_for_the_toc_its_own_keys_come_first_and_the_line_names_it() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"context": "toc"}));
    assert!(
        title_line(&mut session).starts_with("**Keys: toc, vi** · "),
        "{}",
        title_line(&mut session)
    );
    let sheet = sheet(&mut session);
    assert_eq!(titles(&sheet)[..2], ["toc keys", "Move"]);
    assert_eq!(sheet[1], ("j".to_owned(), "next heading".to_owned()));
    let own: Vec<&str> = sheet[1..]
        .iter()
        .take_while(|(key, _)| !key.is_empty())
        .map(|(_, text)| text.as_str())
        .collect();
    assert_eq!(
        own,
        [
            "next heading",
            "previous heading",
            "filter list",
            "find in list",
            "focus document",
            "expand",
            "collapse"
        ]
    );
    assert_eq!(
        sheet.iter().filter(|(_, t)| t == "next heading").count(),
        1,
        "not again among the document's"
    );
    assert_eq!(
        key_for(&sheet, "line down"),
        Some("down"),
        "`j` is the toc's: the document's key that still works"
    );
}

#[test]
fn a_sheet_over_the_budget_shows_whole_groups_says_so_and_keeps_user_bindings() {
    let mut session = Session::new();
    bind(&mut session, "document", "z", "term.suspend");
    // Rows of the toc's own, enough to run the sheet over its budget.
    for (keys, command) in [
        ("y a", "doc.info"),
        ("y b", "doc.text"),
        ("y c", "doc.blocks"),
    ] {
        bind(&mut session, "toc", keys, command);
    }
    call(&mut session, "help.open", json!({"context": "toc"}));
    let sheet = sheet(&mut session);
    let entries = sheet.iter().filter(|(key, _)| !key.is_empty()).count();
    assert!(
        entries <= codeless_core::help::sheet::BUDGET + 1,
        "{entries}"
    );
    assert_eq!(
        titles(&sheet),
        [
            "toc keys",
            "Move",
            "Search",
            "Links & history",
            "Panes",
            "Select",
            "View",
            "Session"
        ],
        "the session group does not fit whole: only the user's row of it"
    );
    let session_rows: Vec<&(String, String)> = sheet
        .iter()
        .skip_while(|(_, title)| title != "Session")
        .skip(1)
        .collect();
    assert_eq!(session_rows, [&("z".to_owned(), "suspend".to_owned())]);
    let text = text(&mut session);
    let more = codeless_core::help::sheet::MORE_BELOW;
    let at = text.find(more).expect("the sheet says it was cut");
    assert!(at < text.find("# All keys").unwrap());
    assert!(
        line_of(&text, "session.close").contains("`q`"),
        "in the reference"
    );
}

#[test]
fn a_rebound_command_shows_its_new_key_and_an_unbound_one_has_no_row() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    assert_eq!(key_for(&sheet(&mut session), "next match"), Some("n"));
    bind(&mut session, "document", "z", "search.next");
    call(&mut session, "help.open", json!({}));
    assert_eq!(key_for(&sheet(&mut session), "next match"), Some("z"));
    for keys in ["z", "n"] {
        call(
            &mut session,
            "keys.unbind",
            json!({"context": "document", "keys": keys}),
        );
    }
    call(&mut session, "help.open", json!({}));
    let sheet = sheet(&mut session);
    assert_eq!(key_for(&sheet, "next match"), None);
    assert_eq!(key_for(&sheet, "previous match"), Some("N"));
}

#[test]
fn the_less_profile_has_no_panes_group_and_is_named() {
    let mut session = Session::new();
    call(&mut session, "keys.profile", json!({"name": "less"}));
    call(&mut session, "help.open", json!({"columns": 3}));
    assert!(
        title_line(&mut session).starts_with("**Keys: document, less** · "),
        "{}",
        title_line(&mut session)
    );
    let sheet = sheet(&mut session);
    assert_eq!(
        titles(&sheet),
        [
            "Move",
            "Search",
            "Links & history",
            "Select",
            "View",
            "Session"
        ],
        "no panes; the cursor mode's entry is all there is to select with"
    );
    assert_eq!(key_for(&sheet, "cursor mode"), Some("esc v"));
}

#[test]
fn a_user_binding_without_a_label_is_under_other_with_the_commands_summary() {
    let mut session = Session::new();
    bind(&mut session, "document", "z", "config.get name=view.wrap");
    bind(&mut session, "document", "y", "no.such_command a=1");
    call(&mut session, "help.open", json!({}));
    let sheet = sheet(&mut session);
    assert_eq!(*titles(&sheet).last().unwrap(), "Other");
    let described = call(&mut session, "rpc.discover", json!({}))["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "config.get")
        .unwrap()["description"]
        .as_str()
        .unwrap()
        .to_owned();
    let shown = key_for(&sheet, "no.such_command a=1");
    assert_eq!(shown, Some("y"));
    let (_, text) = sheet.iter().find(|(key, _)| key == "z").unwrap();
    assert_eq!(*text, summary(&described).replace('`', ""));
}

/// The entries of the history, as their paths.
fn history(session: &mut Session) -> Vec<String> {
    call(session, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["location"]["path"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn opening_the_help_in_the_help_replaces_it_and_adds_no_history_entry() {
    let mut session = Session::new();
    let file = fixture("markdown/prompt.md");
    call(&mut session, "doc.open", json!({ "path": file }));
    call(
        &mut session,
        "nav.update",
        json!({"line": 30, "top_line": 25}),
    );
    call(&mut session, "help.open", json!({"columns": 3}));
    let before = history(&mut session);
    let generation = call(&mut session, "session.info", json!({}))["generation"].clone();
    let again = call(&mut session, "help.open", json!({"columns": 1}));
    assert_eq!(again["kind"], "help");
    assert_eq!(history(&mut session), before);
    assert_eq!(before, [file.clone(), HELP.to_owned()]);
    let info = call(&mut session, "session.info", json!({}));
    assert_eq!(info["current"], HELP);
    assert_ne!(info["generation"], generation, "a client lays it out again");
    assert!(
        text(&mut session).contains("| | **Search** |"),
        "one column"
    );
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], file.as_str());
    assert_eq!(back["pos"]["line"], 30);
    assert_eq!(back["view"]["top_line"], 25);
}

#[test]
fn opening_the_help_in_the_help_keeps_the_line_the_reader_is_on() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    call(
        &mut session,
        "nav.update",
        json!({"line": 12, "top_line": 9}),
    );
    call(&mut session, "help.open", json!({}));
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert_eq!(location["path"], HELP);
    assert_eq!(location["pos"]["line"], 12);
    assert_eq!(location["view"]["top_line"], 9);
    // A help that got shorter: the last line it has.
    let lines = text(&mut session).lines().count();
    call(
        &mut session,
        "nav.update",
        json!({"line": lines, "top_line": lines}),
    );
    call(&mut session, "help.open", json!({"columns": 3}));
    let shorter = text(&mut session).lines().count();
    assert!(shorter < lines);
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert_eq!(location["pos"]["line"], shorter);
}

#[test]
fn opening_the_help_from_another_document_after_it_was_shown_is_a_jump_to_its_top() {
    let mut session = Session::new();
    let file = fixture("markdown/prompt.md");
    call(&mut session, "doc.open", json!({ "path": file }));
    call(&mut session, "help.open", json!({}));
    call(
        &mut session,
        "nav.update",
        json!({"line": 12, "top_line": 9}),
    );
    call(&mut session, "nav.back", json!({}));
    call(&mut session, "help.open", json!({}));
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert_eq!(location["pos"]["line"], 1);
    assert_eq!(history(&mut session), [file, HELP.to_owned()]);
}

/// The sections of the reference in the text of the help: the context
/// and the lines under its heading.
fn reference_sections(text: &str) -> Vec<(&str, Vec<&str>)> {
    let reference = text.split_once("\n# All keys\n").expect("a reference").1;
    let mut sections: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in reference.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            sections.push((name, Vec::new()));
        } else if let Some((_, lines)) = sections.last_mut() {
            lines.push(line);
        }
    }
    sections
}

/// The bindings `keys.effective` lists for `context`, in its order.
fn effective_keys(session: &mut Session, context: &str) -> Vec<Value> {
    call(session, "keys.effective", json!({ "context": context }))["bindings"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn every_reference_entry_of_a_labelled_command_string_holds_its_label() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let text = text(&mut session);
    let mut checked = 0;
    for context in ["document", "toc", "dir", "results", "select", "help"] {
        for b in effective_keys(&mut session, context) {
            let Some(label) = b["label"].as_str().filter(|_| b["context"] == context) else {
                continue;
            };
            let command = b["command"].as_str().unwrap();
            let line = line_of(&text, command);
            let at = line
                .find(label)
                .unwrap_or_else(|| panic!("{label}: {line}"));
            let keys_end = line.find(" - ").unwrap();
            let command_at = line.find(&format!("`{command}`")).unwrap();
            assert!(
                keys_end < at && at < command_at,
                "keys, label, command: {line}"
            );
            checked += 1;
        }
    }
    assert!(checked > 40, "{checked}");
}

#[test]
fn a_label_of_the_sheet_is_found_in_the_reference() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let labels: Vec<String> = sheet(&mut session)
        .into_iter()
        .filter(|(key, _)| !key.is_empty())
        .map(|(_, label)| label)
        .collect();
    let text = text(&mut session);
    let reference = text.split_once("\n# All keys\n").unwrap().1;
    for label in labels {
        assert!(reference.contains(&format!(" - {label} - ")), "{label}");
    }
}

#[test]
fn a_command_string_without_a_label_has_the_entry_it_had() {
    let mut session = Session::new();
    bind(&mut session, "document", "z", "no.such_command a=1");
    call(&mut session, "help.open", json!({}));
    assert_eq!(
        line_of(&text(&mut session), "no.such_command a=1"),
        "- `z` - `no.such_command a=1` - (no description) (user)"
    );
}

#[test]
fn the_entries_of_every_section_are_in_case_insensitive_order_of_their_first_key() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let text = text(&mut session);
    let mut together = false;
    for (context, lines) in reference_sections(&text) {
        let firsts: Vec<&str> = lines
            .iter()
            .filter_map(|line| line.strip_prefix("- `"))
            .map(|rest| rest.split('`').next().unwrap())
            .collect();
        let mut sorted = firsts.clone();
        sorted.sort_by_key(|key| (key.to_lowercase(), key.to_string()));
        assert_eq!(firsts, sorted, "{context}");
        together |= context == "document"
            && firsts
                .windows(2)
                .any(|pair| pair[0].eq_ignore_ascii_case(pair[1]));
    }
    assert!(together, "t and T stand together in the document section");
}

#[test]
fn opening_the_help_leaves_the_order_of_keys_effective_alone() {
    let mut session = Session::new();
    let contexts = ["document", "toc", "results"];
    let before: Vec<Vec<Value>> = contexts.map(|c| effective_keys(&mut session, c)).to_vec();
    call(&mut session, "help.open", json!({}));
    let after: Vec<Vec<Value>> = contexts.map(|c| effective_keys(&mut session, c)).to_vec();
    assert_eq!(before, after);
    let toc: Vec<&str> = before[1]
        .iter()
        .map(|b| b["keys"].as_str().unwrap())
        .collect();
    let mut sorted = toc.clone();
    sorted.sort_by_key(|key| (key.to_lowercase(), key.to_string()));
    assert_ne!(toc, sorted, "keys.effective keeps its own order");
}

#[test]
fn the_sections_that_fall_through_end_with_the_line_about_the_keys_of_document() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let text = text(&mut session);
    let line = "The keys of [document](#document) work here too, unless bound above.";
    for (context, lines) in reference_sections(&text) {
        let last = lines.iter().rev().find(|l| !l.is_empty()).copied();
        let falls = ["toc", "dir", "results", "select", "help", "cursor"].contains(&context);
        assert_eq!(last == Some(line), falls, "{context}: {last:?}");
        assert!(
            falls || !lines.contains(&line),
            "{context} falls through nowhere"
        );
    }
}

/// The links under `spans`, as `(id, target)`.
fn links_of(spans: &Value, out: &mut Vec<(String, String)>) {
    for span in spans.as_array().into_iter().flatten() {
        if let Some(link) = span.get("link") {
            out.push((
                link["id"].as_str().unwrap().to_owned(),
                link["target"].as_str().unwrap().to_owned(),
            ));
        }
        links_of(&span["children"], out);
    }
}

/// A row of the sheet: the key it shows, what it says it does, and the
/// `(id, target)` of the link the key is, if it is one.
type SheetRow = (String, String, Option<(String, String)>);

fn sheet_rows(session: &mut Session) -> Vec<SheetRow> {
    let blocks = call(session, "doc.blocks", json!({}))["blocks"].clone();
    let table = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["kind"] == "table")
        .expect("the help has a sheet")
        .clone();
    let mut out = Vec::new();
    for row in table["rows"].as_array().unwrap() {
        for pair in row.as_array().unwrap().chunks(2) {
            let key = plain(&pair[0]);
            if key.is_empty() {
                continue;
            }
            let mut links = Vec::new();
            links_of(&pair[0], &mut links);
            out.push((key, plain(&pair[1]), links.pop()));
        }
    }
    out
}

fn follow(session: &mut Session, id: &str) -> Value {
    call(session, "nav.follow", json!({ "link": id }))
}

#[test]
fn following_the_key_of_a_sheet_row_goes_to_the_reference_line_with_that_key_and_label() {
    for profile in ["vi", "emacs", "less"] {
        for context in ["document", "toc"] {
            let mut session = Session::new();
            call(&mut session, "keys.profile", json!({ "name": profile }));
            call(
                &mut session,
                "help.open",
                json!({"columns": 3, "context": context}),
            );
            let text = text(&mut session);
            let lines: Vec<&str> = text.lines().collect();
            let rows = sheet_rows(&mut session);
            assert!(rows.len() > 30, "{profile} {context}: {}", rows.len());
            for (key, label, link) in rows {
                let (id, target) = link.unwrap_or_else(|| panic!("{key} is a link"));
                assert!(target.starts_with("#L"), "{target}");
                let at = follow(&mut session, &id);
                assert_eq!(at["location"]["path"], HELP, "{profile} {context} {key}");
                let line = at["location"]["pos"]["line"].as_u64().unwrap() as usize;
                assert_eq!(target, format!("#L{line}"));
                let entry = lines[line - 1];
                assert!(
                    entry.starts_with("- ") && entry.contains(&key),
                    "{profile} {context} {key}: {entry}"
                );
                assert!(
                    entry.contains(&format!(" - {label} - ")),
                    "{profile} {context} {key} {label}: {entry}"
                );
                call(&mut session, "nav.back", json!({}));
            }
        }
    }
}

#[test]
fn a_line_link_and_a_slug_link_of_the_help_move_within_it_and_back_returns() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"columns": 3}));
    call(&mut session, "nav.update", json!({"line": 5}));
    let revision = call(&mut session, "doc.info", json!({}))["revision"].clone();
    let rows = sheet_rows(&mut session);
    let (_, _, link) = rows.into_iter().find(|(key, _, _)| key == "j").unwrap();
    let at = follow(&mut session, &link.unwrap().0);
    assert_eq!(at["kind"], "location");
    assert_eq!(at["location"]["path"], HELP);
    let line = at["location"]["pos"]["line"].as_u64().unwrap();
    assert!(line > 20, "{line}");
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(
        (back["path"].as_str().unwrap(), back["pos"]["line"].as_u64()),
        (HELP, Some(5))
    );

    let links = call(&mut session, "doc.links", json!({}))["links"].clone();
    let slug = links
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["target"] == "#document")
        .expect("the sections that fall through link to document");
    let at = follow(&mut session, slug["id"].as_str().unwrap());
    let text = text(&mut session);
    let heading = text.lines().position(|l| l == "## document").unwrap() + 1;
    assert_eq!(at["location"]["path"], HELP);
    assert_eq!(at["location"]["pos"]["line"].as_u64(), Some(heading as u64));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["pos"]["line"], 5);
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["revision"],
        revision,
        "the help is not generated again"
    );
}

#[test]
fn no_link_of_the_help_is_broken() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({"columns": 3}));
    let links = call(&mut session, "doc.links", json!({"check": true}))["links"].clone();
    let links = links.as_array().unwrap();
    assert!(links.len() > 45, "{}", links.len());
    for link in links {
        assert_eq!(link["broken"], false, "{link}");
    }
}

#[test]
fn the_sheet_of_the_cursor_context_starts_with_its_own_keys_and_the_document_sheet_has_its_entry() {
    let mut session = Session::new();
    call(
        &mut session,
        "help.open",
        json!({"context": "cursor", "columns": 1}),
    );
    assert!(
        title_line(&mut session).starts_with("**Keys: cursor, vi** · "),
        "{}",
        title_line(&mut session)
    );
    let own = sheet(&mut session);
    assert_eq!(titles(&own)[0], "cursor keys");
    let labels: Vec<&str> = own[1..]
        .iter()
        .take_while(|(key, _)| !key.is_empty())
        .map(|(_, label)| label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "char left",
            "char right",
            "row down",
            "row up",
            "next word",
            "previous word",
            "end of word",
            "start of line",
            "end of line",
            "find char",
            "find char back",
            "till char",
            "till char back",
            "leave mode",
            "select text",
            "select lines",
            "copy selection",
        ]
    );
    assert_eq!(key_for(&own, "find char"), Some("f <char>"));
    assert_eq!(key_for(&own, "row down"), Some("j"));
    assert_eq!(key_for(&own, "row up"), Some("k"));
    assert_eq!(key_for(&own, "leave mode"), Some("q"));
    assert_eq!(key_for(&own, "select text"), Some("v"));
    assert_eq!(key_for(&own, "copy selection"), Some("y"));

    call(&mut session, "help.open", json!({"columns": 1}));
    let document = sheet(&mut session);
    assert_eq!(key_for(&document, "cursor mode"), Some("v"));
    assert_eq!(key_for(&document, "leave mode"), None);
    assert_eq!(key_for(&document, "select text"), None);
}
