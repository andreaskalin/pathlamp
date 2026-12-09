//! Link hints on the virtual client: `hints.show`, `hints.type` and
//! `hints.cancel`, and the labels `view.render` draws.

use std::path::PathBuf;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// A directory with `start.md` holding `text`, and `a.md`, `b.md`,
/// `c.md`; returns the path of `start.md`.
fn files(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-hints-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    for name in ["a", "b", "c"] {
        std::fs::write(dir.join(format!("{name}.md")), format!("# {name}\n")).unwrap();
    }
    let start = dir.join("start.md");
    std::fs::write(&start, text).unwrap();
    (tmp, start)
}

/// A viewer with `height` rows for the document, plus the breadcrumbs
/// bar and the status line.
fn viewing(text: &str, height: u16) -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = files(text);
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: height + 2,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn labels(result: &Value) -> Vec<String> {
    result["labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["label"].as_str().unwrap().to_owned())
        .collect()
}

fn typed(view: &mut EventLoop, key: &str) -> Result<Value, Value> {
    dispatch(view, "hints.type", json!({ "key": key }))
}

/// The name of the file the session is at.
fn current(view: &mut EventLoop) -> String {
    let history = ok(view, "nav.history", json!({}));
    let index = history["index"].as_u64().unwrap() as usize;
    let path = history["entries"][index]["location"]["path"]
        .as_str()
        .unwrap();
    path.rsplit('/').next().unwrap().to_owned()
}

const THREE: &str = "[a](a.md)\n\n[b](b.md)\n\n[c](c.md)\n";

fn many(count: usize) -> String {
    (1..=count)
        .map(|n| format!("[l{n}](t{n}.md)\n\n"))
        .collect()
}

#[test]
fn three_links_get_single_character_labels() {
    let (mut view, _tmp) = viewing(THREE, 12);
    let result = ok(&mut view, "hints.show", json!({}));
    assert_eq!(labels(&result), ["a", "s", "d"]);
}

#[test]
fn thirty_links_get_two_character_labels() {
    let (mut view, _tmp) = viewing(&many(30), 70);
    let result = ok(&mut view, "hints.show", json!({}));
    let labels = labels(&result);
    assert_eq!(labels.len(), 30);
    assert!(labels.iter().all(|l| l.chars().count() == 2), "{labels:?}");
}

#[test]
fn nine_links_still_get_one_character_and_ten_two() {
    let (mut view, _tmp) = viewing(&many(9), 40);
    assert!(
        labels(&ok(&mut view, "hints.show", json!({})))
            .iter()
            .all(|l| l.len() == 1)
    );
    let (mut view, _tmp) = viewing(&many(10), 40);
    assert!(
        labels(&ok(&mut view, "hints.show", json!({})))
            .iter()
            .all(|l| l.len() == 2)
    );
}

#[test]
fn a_unique_label_follows_at_once() {
    let (mut view, _tmp) = viewing(THREE, 12);
    ok(&mut view, "hints.show", json!({}));
    let result = ok(&mut view, "hints.type", json!({"key": "s"}));
    assert_eq!(result["kind"], "location");
    assert_eq!(current(&mut view), "b.md");
}

#[test]
fn two_keys_follow_when_labels_have_two() {
    let (mut view, _tmp) = viewing(&many(10), 40);
    let shown = ok(&mut view, "hints.show", json!({}));
    let label = labels(&shown)[9].clone();
    let mut keys = label.chars();
    let (first, second) = (keys.next().unwrap(), keys.next().unwrap());
    let pending = typed(&mut view, &first.to_string()).unwrap();
    assert_eq!(pending["kind"], "pending");
    assert_eq!(pending["typed"], first.to_string());
    // `t10.md` does not exist: the follow fails, and the hints are over.
    let error = typed(&mut view, &second.to_string()).unwrap_err();
    assert_eq!(error["data"]["kind"], "nav.no_target");
    let again = typed(&mut view, "a").unwrap_err();
    assert_eq!(again["data"]["kind"], "hints.inactive");
}

#[test]
fn links_to_one_target_share_a_label() {
    let (mut view, _tmp) = viewing("[x](a.md)\n\n[y](b.md)\n\n[z](a.md)\n", 12);
    let result = ok(&mut view, "hints.show", json!({}));
    assert_eq!(labels(&result), ["a", "s"]);
    assert_eq!(result["labels"][0]["links"].as_array().unwrap().len(), 2);
    ok(&mut view, "hints.type", json!({"key": "a"}));
    assert_eq!(current(&mut view), "a.md");
}

#[test]
fn cancel_leaves_the_viewport_as_it_was() {
    let (mut view, _tmp) = viewing(&many(12), 8);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 3}),
    );
    let before = ok(&mut view, "view.info", json!({}));
    let screen = ok(&mut view, "view.render", json!({}));
    ok(&mut view, "hints.show", json!({}));
    ok(&mut view, "hints.cancel", json!({}));
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
    assert_eq!(ok(&mut view, "view.render", json!({})), screen);
    let error = dispatch(&mut view, "hints.cancel", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "hints.inactive");
}

#[test]
fn an_upper_case_key_follows_the_same_link() {
    let (mut view, _tmp) = viewing(THREE, 12);
    ok(&mut view, "hints.show", json!({}));
    ok(&mut view, "hints.type", json!({"key": "D"}));
    assert_eq!(current(&mut view), "c.md");
}

#[test]
fn a_key_no_label_continues_with_ends_the_hints() {
    let (mut view, _tmp) = viewing(THREE, 12);
    ok(&mut view, "hints.show", json!({}));
    let error = typed(&mut view, "z").unwrap_err();
    assert_eq!(error["data"]["kind"], "hints.no_match");
    assert_eq!(
        typed(&mut view, "a").unwrap_err()["data"]["kind"],
        "hints.inactive"
    );
}

#[test]
fn more_than_one_key_per_call_is_refused() {
    let (mut view, _tmp) = viewing(THREE, 12);
    ok(&mut view, "hints.show", json!({}));
    assert_eq!(
        typed(&mut view, "as").unwrap_err()["data"]["kind"],
        "hints.bad_key"
    );
}

#[test]
fn no_visible_link_is_nothing_to_do() {
    let (mut view, _tmp) = viewing("no links here\n", 12);
    let error = dispatch(&mut view, "hints.show", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "hints.no_links");
}

#[test]
fn only_the_visible_links_are_labelled() {
    let (mut view, _tmp) = viewing(&many(12), 8);
    let result = ok(&mut view, "hints.show", json!({}));
    assert!(labels(&result).len() < 12);
}

#[test]
fn view_render_draws_each_label_over_its_link() {
    let (mut view, _tmp) = viewing("[pearl](a.md)\n\n[beta](b.md)\n\n[gamma](c.md)\n", 8);
    ok(&mut view, "hints.show", json!({}));
    let lines = ok(&mut view, "view.render", json!({}))["lines"].clone();
    // Without the bar and the status line, which hold the temporary path.
    let document: Vec<&str> = lines
        .as_array()
        .unwrap()
        .iter()
        .skip(1)
        .map(|l| l.as_str().unwrap())
        .take(7)
        .collect();
    insta::assert_snapshot!(document.join("\n"));
}

#[test]
fn typing_narrows_the_labels_on_screen() {
    let (mut view, _tmp) = viewing(&many(10), 40);
    let shown = ok(&mut view, "hints.show", json!({}));
    let first = labels(&shown)[0].chars().next().unwrap().to_string();
    ok(&mut view, "hints.type", json!({"key": first}));
    let screen = ok(&mut view, "view.render", json!({}))["lines"].to_string();
    // The first key is typed: only the second key of the candidates shows.
    assert!(!screen.contains(&format!("\"{first}{first}")), "{screen}");
}

#[test]
fn keys_resolve_in_the_hints_context_while_hints_are_shown() {
    let (mut view, _tmp) = viewing(THREE, 12);
    let fed = |view: &mut EventLoop, keys: &str| {
        ok(view, "keys.feed", json!({"keys": keys}))["dispatched"][0]["command"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(fed(&mut view, "f"), "hints.show");
    assert_eq!(fed(&mut view, "esc"), "hints.cancel");
    assert_eq!(fed(&mut view, "f"), "hints.show");
    assert_eq!(fed(&mut view, "s"), "hints.type key=s");
    assert_eq!(current(&mut view), "b.md");
    // Followed: the context is the document's again.
    assert_eq!(fed(&mut view, "f"), "hints.show");
}

#[test]
fn a_no_match_key_gives_the_keys_back_to_the_document() {
    let (mut view, _tmp) = viewing(THREE, 12);
    let fed = |view: &mut EventLoop, keys: &str| {
        ok(view, "keys.feed", json!({"keys": keys}))["dispatched"][0]["command"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    fed(&mut view, "f");
    fed(&mut view, "z");
    assert_eq!(fed(&mut view, "f"), "hints.show");
}

#[test]
fn pane_focus_changes_leave_the_hints_context_on_top() {
    let (mut view, _tmp) = viewing(THREE, 12);
    let fed = |view: &mut EventLoop, keys: &str| {
        ok(view, "keys.feed", json!({"keys": keys}))["dispatched"][0]["command"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    ok(
        &mut view,
        "pane.open",
        json!({"name": "toc", "focus": false}),
    );
    fed(&mut view, "f");
    ok(&mut view, "pane.focus", json!({"name": "toc"}));
    assert_eq!(fed(&mut view, "esc"), "hints.cancel");
    // The toc has focus, and its own context is intact below the hints.
    assert_eq!(fed(&mut view, "f"), "prompt.open kind=filter");
}

#[test]
fn opening_a_pane_ends_the_hints_and_their_context() {
    let (mut view, _tmp) = viewing(THREE, 12);
    let fed = |view: &mut EventLoop, keys: &str| {
        ok(view, "keys.feed", json!({"keys": keys}))["dispatched"]
            .as_array()
            .unwrap()
            .len()
    };
    fed(&mut view, "f");
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    assert_eq!(
        dispatch(&mut view, "hints.cancel", json!({})).unwrap_err()["data"]["kind"],
        "hints.inactive"
    );
    // The toc's context, not `hints`: `esc` leaves the pane there.
    let result = ok(&mut view, "keys.feed", json!({"keys": "esc"}));
    assert_eq!(
        result["dispatched"][0]["command"],
        "pane.focus name=document"
    );
}
