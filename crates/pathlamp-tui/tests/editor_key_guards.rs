//! What `E` as a key for the editor must not take over, in every shipped
//! profile: a prompt takes it as text, and a binding of the reader's own
//! wins.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_keymap::PROFILE_NAMES;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

/// A viewer in `profile` on a text file.
fn viewing(profile: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-editor-guards-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("doc.txt");
    std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 80,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "keys.profile", json!({"name": profile}));
    (view, tmp)
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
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
            return result.unwrap();
        }
    }
}

/// The command strings the key `E` ran.
fn capital_e(view: &mut EventLoop) -> Vec<String> {
    ok(view, "keys.feed", json!({"keys": "E"}))["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn capital_e_in_a_search_prompt_is_text() {
    for profile in PROFILE_NAMES {
        let (mut view, _tmp) = viewing(profile);
        ok(&mut view, "prompt.open", json!({"kind": "search"}));
        let ran = capital_e(&mut view);
        assert_eq!(ran, ["prompt.edit action=insert text=E"], "{profile}");
        let rendered = ok(&mut view, "view.render", json!({}));
        let status = rendered["lines"].as_array().unwrap().last().unwrap();
        assert!(
            status.as_str().unwrap().trim_start().starts_with("/E"),
            "{status}"
        );
    }
}

#[test]
fn a_binding_of_the_readers_own_wins_over_capital_e() {
    for profile in PROFILE_NAMES {
        let (mut view, _tmp) = viewing(profile);
        ok(
            &mut view,
            "keys.bind",
            json!({"context": "document", "keys": "E", "command": "view.wrap"}),
        );
        assert_eq!(capital_e(&mut view), ["view.wrap"], "{profile}");
    }
}
