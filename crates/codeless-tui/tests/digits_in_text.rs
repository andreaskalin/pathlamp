//! A digit typed where text is typed is a digit, on the virtual client:
//! the command prompt, the search prompt and the link hints take digits
//! as keys, and `keys.feed` counts nothing there. In the document a count
//! is still a count.
//!
//! Labels are made of the hint alphabet (`asdfghjkl`), which no command
//! changes, so a label never holds a digit; the hints test shows that a
//! digit typed in the `hints` context reaches `hints.type` as that key.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};

fn viewing() -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-digits-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("start.md");
    let mut text = String::from("[a](a.md) [b](b.md)\n\n");
    for n in 1..=30 {
        text.push_str(&format!("paragraph {n}\n\n"));
    }
    std::fs::write(&path, text).unwrap();
    std::fs::write(dir.join("a.md"), "# a\n").unwrap();
    std::fs::write(dir.join("b.md"), "# b\n").unwrap();
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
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
    view.turn().unwrap();
    answer
        .try_recv()
        .unwrap()
        .map_err(|error| serde_json::to_value(error).unwrap())
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap()
}

fn feed(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({ "keys": keys }))
}

/// The text of the open prompt line.
fn line(view: &mut EventLoop) -> String {
    let edited = ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": "" }),
    );
    edited["text"].as_str().unwrap().to_owned()
}

fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

#[test]
fn digits_typed_in_the_command_prompt_are_in_the_line() {
    let mut view = viewing();
    ok(&mut view, "prompt.open", json!({ "kind": "command" }));
    feed(&mut view, "a 5 b 0 7");
    assert_eq!(line(&mut view), "a5b07");
}

#[test]
fn digits_typed_in_the_search_prompt_are_in_the_line() {
    let mut view = viewing();
    ok(
        &mut view,
        "prompt.open",
        json!({ "kind": "search", "direction": "forward" }),
    );
    feed(&mut view, "a 5 b 0 7");
    assert_eq!(line(&mut view), "a5b07");
}

#[test]
fn a_prompt_opened_by_a_key_in_the_same_feed_takes_the_digits_after_it() {
    let mut view = viewing();
    feed(&mut view, ": a 5 b 0 7");
    assert_eq!(line(&mut view), "a5b07");
}

#[test]
fn a_digit_typed_in_hints_is_that_key_and_starts_no_count() {
    let mut view = viewing();
    ok(&mut view, "hints.show", json!({}));
    let fed = feed(&mut view, "5");
    assert_eq!(
        fed["dispatched"].as_array().map(Vec::len),
        Some(1),
        "the digit is a key of the hints context: {fed}"
    );
}

proptest! {
    /// Whatever printable keys are typed into the prompt, digits included,
    /// the line is those keys, in order.
    #[test]
    fn the_prompt_line_is_the_keys_typed(
        text in prop::collection::vec(prop::sample::select(
            "abcxyz0123456789.-_/=ZQ".chars().collect::<Vec<_>>()), 0..24)
    ) {
        let mut view = viewing();
        ok(&mut view, "prompt.open", json!({ "kind": "command" }));
        let keys: Vec<String> = text.iter().map(char::to_string).collect();
        if !keys.is_empty() {
            feed(&mut view, &keys.join(" "));
        }
        prop_assert_eq!(line(&mut view), text.iter().collect::<String>());
    }
}
