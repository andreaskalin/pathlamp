//! The external URL policy, beyond `external_policy.rs`: what the
//! commands that answer the question of `ask` return, what the
//! `command` policy tells when it started the program, and that a
//! session with no `clip.copy` only tells so.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const URL: &str = "https://e.org/a";

fn document(url: &str) -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cl-extres-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let start = dir.join("s.md");
    std::fs::write(&start, format!("[x](<{url}>)\n")).unwrap();
    start
}

/// A view of a document with one link, to `url`, in a session with no
/// `clip.copy`, with the policy `open`.
fn viewing(url: &str, open: &str) -> EventLoop {
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 100,
        height: 6,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(document(url).to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "nav.external_open", "value": open }),
    );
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

fn status(view: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

/// Focuses the link and follows it.
fn follow(view: &mut EventLoop) -> Value {
    ok(view, "keys.feed", json!({ "keys": "tab" }));
    ok(view, "view.follow", json!({}))
}

#[test]
fn the_command_policy_tells_which_program_it_started_with_which_url() {
    let mut view = viewing(URL, "command");
    ok(
        &mut view,
        "config.set",
        json!({ "name": "nav.external_command", "value": "/bin/true --x" }),
    );
    assert_eq!(follow(&mut view)["kind"], "external");
    let row = status(&mut view);
    assert!(row.contains(&format!("started /bin/true: {URL}")), "{row}");
}

#[test]
fn a_url_the_command_policy_does_not_run_is_shown_and_nothing_else_is_told() {
    let mut view = viewing("ftp://h.example/f", "command");
    follow(&mut view);
    let row = status(&mut view);
    assert!(row.contains("  ftp://h.example/f "), "{row}");
    assert!(!row.contains("nav.external_command"), "{row}");
    assert!(!row.contains("started"), "{row}");
}

#[test]
fn without_a_clip_copy_the_copy_policy_tells_that_and_follows_all_the_same() {
    let mut view = viewing(URL, "copy");
    assert_eq!(follow(&mut view), json!({ "kind": "external", "url": URL }));
    let row = status(&mut view);
    assert!(row.contains("unknown command `clip.copy`"), "{row}");
}

#[test]
fn answering_yes_returns_the_link_as_followed_and_closes_the_question() {
    let mut view = viewing(URL, "ask");
    follow(&mut view);
    assert!(status(&mut view).contains(&format!("copy {URL}? y/n")));
    assert_eq!(
        ok(&mut view, "hints.type", json!({ "key": "y" })),
        json!({ "kind": "external", "url": URL })
    );
    let row = status(&mut view);
    assert!(row.contains("unknown command `clip.copy`"), "{row}");
    let again = dispatch(&mut view, "hints.type", json!({ "key": "y" })).unwrap_err();
    assert_eq!(again["data"]["kind"], "hints.inactive", "{again}");
}

#[test]
fn any_other_answer_returns_dismissed_and_tells_nothing() {
    for key in ["n", "Y", "yy", "", "a"] {
        let mut view = viewing(URL, "ask");
        follow(&mut view);
        assert_eq!(
            ok(&mut view, "hints.type", json!({ "key": key })),
            json!({ "kind": "dismissed" }),
            "{key}"
        );
        let row = status(&mut view);
        assert!(!row.contains("y/n") && !row.contains("clip.copy"), "{row}");
    }
}

#[test]
fn hints_cancel_closes_the_question_once() {
    let mut view = viewing(URL, "ask");
    follow(&mut view);
    assert_eq!(ok(&mut view, "hints.cancel", json!({})), json!({}));
    let row = status(&mut view);
    assert!(!row.contains("y/n") && !row.contains("clip.copy"), "{row}");
    let again = dispatch(&mut view, "hints.cancel", json!({})).unwrap_err();
    assert_eq!(again["data"]["kind"], "hints.inactive", "{again}");
}

#[test]
fn yes_to_a_question_copies_even_when_the_policy_has_since_become_command() {
    let mut view = viewing(URL, "ask");
    follow(&mut view);
    ok(
        &mut view,
        "config.set",
        json!({ "name": "nav.external_open", "value": "command" }),
    );
    // Still the question that was asked: yes copies, it does not run.
    ok(&mut view, "hints.type", json!({ "key": "y" }));
    let row = status(&mut view);
    assert!(row.contains("clip.copy"), "{row}");
    assert!(!row.contains("nav.external_command"), "{row}");
}
