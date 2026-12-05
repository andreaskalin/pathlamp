//! Text shown on one row holds what `codeless_text::sanitise_line`
//! gives (release 2, sanitise-line), through the commands that show
//! it: a directory entry's name and error (`dir.open`, `dir.expand`), a
//! `search.tree` result line, the help's code span of a user binding
//! (`help.open`), and `wire::encode` for a tag character.
//!
//! The hostile name holds ESC (a CSI), U+202E (right-to-left override)
//! and U+E0041 (TAG LATIN CAPITAL LETTER A). On one row each becomes
//! one U+FFFD: ESC too, not its caret form.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_core::Session;
use codeless_core::jobs::handle_job;
use codeless_core::wire::encode;
use codeless_text::sanitise_line;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// ESC, U+202E and U+E0041 in a name.
const HOSTILE: &str = "a\u{1b}[2Jb\u{202e}c\u{e0041}d";
/// [`HOSTILE`] as one row shows it.
const SHOWN: &str = "a\u{fffd}[2Jb\u{fffd}c\u{fffd}d";

/// The characters that must never be shown raw.
const BAD: [char; 3] = ['\u{1b}', '\u{202e}', '\u{e0041}'];

fn assert_none_raw(text: &str) {
    for bad in BAD {
        assert!(!text.contains(bad), "{bad:?} raw in {text:?}");
    }
}

/// A fresh, empty directory of this test, canonical.
fn directory(name: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cl-sanitise-line-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::canonicalize(dir).unwrap()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn text(session: &mut Session) -> String {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn lines(session: &mut Session) -> Vec<String> {
    text(session).split('\n').map(str::to_owned).collect()
}

#[test]
fn the_fixture_is_what_sanitise_line_shows() {
    assert_eq!(sanitise_line(HOSTILE), SHOWN);
}

// A file name.

#[test]
fn a_directory_entry_name_shows_as_sanitise_line_shows_it() {
    let base = directory("dir-name");
    fs::write(base.join(format!("{HOSTILE}.md")), "x").unwrap();
    fs::create_dir(base.join(HOSTILE)).unwrap();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    let lines = lines(&mut session);
    assert_eq!(
        lines,
        [
            format!("{}/", sanitise_line(HOSTILE)),
            sanitise_line(&format!("{HOSTILE}.md")),
        ]
    );
    assert_eq!(lines, [format!("{SHOWN}/"), format!("{SHOWN}.md")]);
    assert_none_raw(&shown_spans(&mut session));
}

#[test]
fn a_directory_entry_error_shows_its_message_as_sanitise_line_shows_it() {
    let base = directory("dir-error");
    let sub = base.join(HOSTILE);
    fs::create_dir(&sub).unwrap();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    fs::remove_dir_all(&sub).unwrap();
    call(&mut session, "dir.expand", json!({"path": sub}));
    let line = lines(&mut session).remove(0);
    assert_none_raw(&line);
    let prefix = format!("{SHOWN}/ [error: ");
    let message = line
        .strip_prefix(&prefix)
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_else(|| panic!("{prefix:?}…] in {line:?}"));
    assert_eq!(sanitise_line(message), message, "{line:?}");
}

// A search result line.

#[test]
fn a_search_tree_file_and_matched_line_show_as_sanitise_line_shows_them() {
    let base = directory("search");
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("src")).unwrap();
    fs::write(
        base.join("src").join(format!("{HOSTILE}.rs")),
        format!("needle {HOSTILE} end\n"),
    )
    .unwrap();
    let mut session = Session::new();
    let handle = call(
        &mut session,
        "search.tree",
        json!({"pattern": "needle", "path": base.join("src")}),
    );
    let job = handle_job(&handle)
        .unwrap_or_else(|| panic!("not a handle: {handle}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let text = text(&mut session);
    assert_none_raw(&text);
    let lines: Vec<&str> = text.split('\n').collect();
    let file = lines
        .iter()
        .find(|line| line.ends_with(".rs"))
        .unwrap_or_else(|| panic!("a file line in {lines:?}"));
    assert_eq!(*file, format!("src/{SHOWN}.rs"), "{lines:?}");
    let matched = lines
        .iter()
        .find(|line| line.contains("needle"))
        .unwrap_or_else(|| panic!("a matched line in {lines:?}"));
    let shown = format!("needle {SHOWN} end");
    assert!(matched.ends_with(&shown), "{matched:?}");
    assert!(
        matched.ends_with(&sanitise_line(&format!("needle {HOSTILE} end"))),
        "{matched:?}"
    );
    assert_none_raw(&shown_spans(&mut session));
}

// A help key.

#[test]
fn a_user_binding_in_the_help_shows_as_sanitise_line_shows_it() {
    let mut session = Session::new();
    let command = format!("config.get name={HOSTILE}");
    call(
        &mut session,
        "keys.bind",
        json!({"context": "document", "keys": "z", "command": command}),
    );
    call(&mut session, "help.open", json!({}));
    assert_none_raw(&text(&mut session));
    assert_none_raw(&shown_spans(&mut session));
    let blocks = call(&mut session, "doc.blocks", json!({}))["blocks"].clone();
    let mut code = Vec::new();
    spans(&blocks, "code", &mut code);
    let shown: Vec<&String> = code
        .iter()
        .filter(|c| c.starts_with("config.get name="))
        .collect();
    assert!(!shown.is_empty(), "the binding's code span in {code:?}");
    for span in shown {
        assert_eq!(span, &format!("config.get name={SHOWN}"));
        assert_eq!(span, &sanitise_line(&command));
    }
}

/// The text of every span of the current document, joined: what is
/// shown. A link's target is not shown, and holds the path as it is.
fn shown_spans(session: &mut Session) -> String {
    fn of(value: &Value, out: &mut String) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    match (key.as_str(), value) {
                        ("text", Value::String(text)) => out.push_str(text),
                        ("link", _) => {}
                        _ => of(value, out),
                    }
                }
            }
            Value::Array(values) => values.iter().for_each(|value| of(value, out)),
            _ => {}
        }
    }
    let mut out = String::new();
    of(&call(session, "doc.blocks", json!({}))["blocks"], &mut out);
    out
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
        if let Some(rows) = block["rows"].as_array() {
            for row in rows {
                for cell in row.as_array().into_iter().flatten() {
                    of_spans(cell, kind, out);
                }
            }
        }
        spans(&block["children"], kind, out);
    }
}

// The wire.

#[test]
fn encode_writes_a_tag_character_as_its_utf16_escape_pair() {
    let value = json!({ "text": "a\u{e0041}b", "k\u{e0041}": ["\u{e007f}"] });
    let out = encode(&value);
    assert!(
        !out.chars()
            .any(|c| ('\u{e0000}'..='\u{e007f}').contains(&c)),
        "{out:?}"
    );
    // JSON writes a character outside the BMP as its UTF-16 surrogate
    // pair: U+E0041 is U+DB40 U+DC41, U+E007F is U+DB40 U+DC7F. Lower-case
    // hex, as `encode` writes its other escapes.
    let tag_a = ["\\", "udb40", "\\", "udc41"].concat();
    let cancel = ["\\", "udb40", "\\", "udc7f"].concat();
    assert!(out.contains(&format!("\"text\":\"a{tag_a}b\"")), "{out}");
    assert!(out.contains(&format!("\"k{tag_a}\":")), "{out}");
    assert!(out.contains(&format!("[\"{cancel}\"]")), "{out}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        value,
        "lossless"
    );
}

#[test]
fn encode_escapes_every_unsafe_character_and_nothing_else_changes() {
    let hostile = format!("x{HOSTILE}\u{85}\u{2066}\u{200d}\u{e0080}\u{8a9e}y");
    let value = json!({ "text": hostile });
    let out = encode(&value);
    assert!(!out.chars().any(codeless_text::is_unsafe), "{out:?}");
    assert!(
        out.contains("\u{200d}\u{e0080}\u{8a9e}y"),
        "safe characters stay readable: {out}"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        value,
        "lossless"
    );
}
