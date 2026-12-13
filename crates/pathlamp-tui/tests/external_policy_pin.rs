//! Regression pins for the external URL policy: behaviour that holds
//! today and must keep holding when the policy is applied (P13, and the
//! sanitising of the message line). They are not red tests.

use std::cell::RefCell;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
}

fn recording(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Records the text (a test double).",
        ),
        |params: CopyParams| {
            COPIED.with(|c| c.borrow_mut().push(params.text.clone()));
            Ok::<_, Error>(Sent {
                bytes: params.text.len(),
            })
        },
    )
}

fn document(text: &str) -> (tempfile::TempDir, String) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-extpin-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(format!("{}.md", text.len()));
    std::fs::write(&path, text).unwrap();
    (tmp, path.to_str().unwrap().to_owned())
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    answer.try_recv().unwrap().unwrap()
}

#[test]
fn nav_follow_on_an_external_url_only_reports_it_and_copies_nothing() {
    COPIED.with(|c| c.borrow_mut().clear());
    let mut session = Session::with_extensions(&[recording]);
    let (_tmp, path) = document("[x](https://example.org/a)\n");
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let result = session
        .dispatch("nav.follow", json!({ "link": "l1" }))
        .unwrap();
    assert_eq!(result["kind"], "external");
    assert_eq!(result["url"], "https://example.org/a");
    assert!(COPIED.with(|c| c.borrow().is_empty()));
}

#[test]
fn a_hostile_url_followed_through_the_hints_never_reaches_the_message_line_raw() {
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[pathlamp_tui::register, recording]);
    let mut view = EventLoop::new(
        session,
        Client::new_virtual(caps),
        Size {
            width: 80,
            height: 8,
        },
    );
    let text = "[x](<https://evil.example/a&#27;]0;PWNED&#7;&#155;&#8238;b>)\n";
    let (_tmp, path) = document(text);
    view.open(&path, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    dispatch(&mut view, "keys.feed", json!({ "keys": "f" }));
    dispatch(&mut view, "keys.feed", json!({ "keys": "a" }));
    let screen = dispatch(&mut view, "view.render", json!({}));
    for line in screen["lines"].as_array().unwrap() {
        let line = line.as_str().unwrap();
        assert!(
            !line
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}')),
            "{line:?}"
        );
    }
}
