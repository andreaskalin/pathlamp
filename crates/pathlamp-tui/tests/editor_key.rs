//! `E` is `user.open_editor` in every shipped profile, on the virtual
//! client (less has its own `v` too): the binding, its label on the key
//! sheet, and what it says in the help, which is no file. No test here
//! presses `E` on a file, which would start the reader's own editor: that
//! is tested on the real
//! binary (`crates/pathlamp/tests/editor_key.rs`).

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_keymap::{PROFILE_NAMES, labels};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

/// A viewer in `profile` on a text file, tall enough for the whole help.
fn viewing(profile: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-editor-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("doc.txt");
    std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 200,
        height: 400,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "keys.profile", json!({"name": profile}));
    (view, tmp)
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap()
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

#[test]
fn capital_e_in_the_document_is_open_in_editor_in_every_profile() {
    for profile in PROFILE_NAMES {
        let (mut view, _tmp) = viewing(profile);
        let listed = ok(&mut view, "keys.effective", json!({"context": "document"}));
        let row = listed["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["keys"] == "E")
            .unwrap_or_else(|| panic!("{profile}: `E` is not bound"));
        assert_eq!(row["command"], "user.open_editor", "{profile}: {row}");
        assert_eq!(row["label"], "open in editor", "{profile}: {row}");
    }
    let label = labels().get("user.open_editor").expect("a label");
    assert_eq!(label.group, "session");
}

#[test]
fn the_key_sheet_has_open_in_editor_in_every_profile() {
    for profile in PROFILE_NAMES {
        let (mut view, _tmp) = viewing(profile);
        ok(&mut view, "help.open", json!({}));
        let rows = screen(&mut view);
        // The sheet has one key for a command: less's own, where it has one.
        let key = if profile == "less" { "v" } else { "E" };
        // The key, then its label: cells of the sheet's table.
        assert!(
            rows.iter().any(|row| {
                row.find("open in editor").is_some_and(|at| {
                    row[..at]
                        .split(|c: char| c.is_whitespace() || c == '│' || c == '|')
                        .rfind(|word| !word.is_empty())
                        == Some(key)
                })
            }),
            "{profile}: {:#?}",
            &rows[..rows.len().min(40)]
        );
    }
}

#[test]
fn capital_e_in_the_help_says_that_the_help_is_no_file() {
    for profile in PROFILE_NAMES {
        let (mut view, _tmp) = viewing(profile);
        ok(&mut view, "help.open", json!({}));
        let refused = dispatch(&mut view, "user.open_editor", json!({})).unwrap_err();
        assert_eq!(refused["data"]["kind"], "doc.not_a_file", "{refused}");
        let fed = ok(&mut view, "keys.feed", json!({"keys": "E"}));
        let ran = &fed["dispatched"][0];
        assert_eq!(ran["command"], "user.open_editor", "{profile}: {fed}");
        assert_eq!(ran["error"], refused, "{profile}: {fed}");
    }
}
