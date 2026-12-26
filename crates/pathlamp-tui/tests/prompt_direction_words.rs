//! Every word that `direction` of `prompt.open` and `prompt.edit` takes,
//! the aliases among them: `forward` and `next` are one, `back`,
//! `backward` and `prev` the other. Through the command dispatcher.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const FORWARD: [&str; 2] = ["forward", "next"];
const BACKWARD: [&str; 3] = ["back", "backward", "prev"];

const SIZE: Size = Size {
    width: 60,
    height: 14,
};

/// Headings on lines 1, 5, 9 and 13.
const PLAN: &str = "\
# Plan

needle

## One

needle

## Two

needle

## Three
";

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

struct Fixture {
    view: EventLoop,
    _tmp: tempfile::TempDir,
}

fn viewing() -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-direction-words-")
        .tempdir()
        .unwrap();
    let file = std::fs::canonicalize(tmp.path()).unwrap().join("plan.md");
    std::fs::write(&file, PLAN).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(file.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    Fixture { view, _tmp: tmp }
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
            return result.unwrap_or_else(|e| panic!("{method}: {e}"));
        }
    }
}

fn line(view: &mut EventLoop) -> u64 {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

/// The line a search for `needle` from line 8 goes to, with the prompt
/// opened by `word`.
fn found(word: &str) -> u64 {
    let mut fixture = viewing();
    let view = &mut fixture.view;
    let path = ok(view, "doc.info", json!({}))["path"].clone();
    ok(view, "nav.goto", json!({"path": path, "line": 8}));
    ok(
        view,
        "prompt.open",
        json!({"kind": "search", "direction": word}),
    );
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": "needle"}),
    );
    ok(view, "prompt.accept", json!({}));
    line(view)
}

#[test]
fn guard_every_forward_word_opens_a_search_that_looks_forward() {
    for word in FORWARD {
        assert_eq!(found(word), 11, "{word}");
    }
}

#[test]
fn guard_every_backward_word_opens_a_search_that_looks_backward() {
    for word in BACKWARD {
        assert_eq!(found(word), 7, "{word}");
    }
}

fn edit(session: &mut Session, params: Value) -> Value {
    session.dispatch("prompt.edit", params).unwrap()
}

/// `abc` typed and the cursor between `a` and `b`.
fn typed() -> Session {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    edit(&mut session, json!({"action": "insert", "text": "abc"}));
    edit(
        &mut session,
        json!({"action": "move_line", "direction": "back"}),
    );
    edit(&mut session, json!({"action": "move_char"}));
    session
}

/// `delete_char` goes back by default, so what goes forward was asked.
#[test]
fn guard_every_forward_word_edits_forward() {
    for word in FORWARD {
        let result = edit(
            &mut typed(),
            json!({"action": "delete_char", "direction": word}),
        );
        assert_eq!(result["text"], "ac", "{word}");
    }
}

/// `move_line` goes forward by default, so what goes back was asked.
#[test]
fn guard_every_backward_word_edits_backward() {
    for word in BACKWARD {
        let result = edit(
            &mut typed(),
            json!({"action": "move_line", "direction": word}),
        );
        assert_eq!(result["cursor"], 0, "{word}");
    }
}

/// The line of the heading accepted in the heading finder, opened on the
/// first heading, after a `select` with each of `words`.
fn picked(words: &[&str]) -> u64 {
    let mut fixture = viewing();
    let view = &mut fixture.view;
    ok(view, "prompt.open", json!({"kind": "headings"}));
    for word in words {
        ok(
            view,
            "prompt.edit",
            json!({"action": "select", "direction": word}),
        );
    }
    ok(view, "prompt.accept", json!({}));
    line(view)
}

#[test]
fn guard_every_word_moves_the_selection_of_a_finder_its_way() {
    for word in FORWARD {
        assert_eq!(picked(&[word, word]), 9, "{word}");
    }
    for word in BACKWARD {
        assert_eq!(picked(&["next", "next", word]), 5, "{word}");
    }
}
