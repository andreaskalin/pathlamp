//! The external URL policy, beyond `external_policy.rs`: the command
//! `view.answer` that answers the question of `ask`, the keys of the
//! `ask` context, a question that ends when its document is left, what
//! the `command` policy tells when it started the program, and a
//! session with no `clip.copy`.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_layout::Glyphs;
use codeless_term::{Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const URL: &str = "https://e.org/a";

thread_local! {
    /// The texts the recording `clip.copy` was given on this thread.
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

/// A `clip.copy` that records the text and succeeds.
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

/// Takes the texts recorded so far.
fn copied() -> Vec<String> {
    COPIED.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// A file with one link, to `url`, and beside it `other.md`.
fn document(url: &str) -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cl-extres-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("other.md"), "# other\n\n[in](s.md)\n").unwrap();
    let start = dir.join("s.md");
    std::fs::write(&start, format!("[x](<{url}>)\n\n[o](other.md)\n")).unwrap();
    start
}

/// What a session is extended with.
type Extension = fn(&mut Registry) -> Result<(), RegisterError>;

fn viewing_with(extensions: &[Extension], url: &str, open: &str) -> (EventLoop, PathBuf) {
    COPIED.with(|c| c.borrow_mut().clear());
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(extensions);
    let size = Size {
        width: 100,
        height: 6,
    };
    let path = document(url);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "nav.external_open", "value": open }),
    );
    (view, path)
}

/// A view of a document with one link, to `url`, with the policy
/// `open` and a recording `clip.copy`.
fn viewing(url: &str, open: &str) -> EventLoop {
    viewing_with(&[codeless_tui::register, recording], url, open).0
}

/// The same in a session with no `clip.copy`.
fn viewing_without_copy(url: &str, open: &str) -> EventLoop {
    viewing_with(&[codeless_tui::register], url, open).0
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
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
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

fn keys(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({ "keys": keys }))
}

fn status(view: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

/// Focuses the first link and follows it.
fn follow(view: &mut EventLoop) -> Value {
    keys(view, "tab");
    ok(view, "view.follow", json!({}))
}

/// A view with the question about [`URL`] open.
fn asking() -> EventLoop {
    let mut view = viewing(URL, "ask");
    follow(&mut view);
    assert!(status(&mut view).contains(&format!("copy {URL}? y/n")));
    view
}

// `view.answer`.

#[test]
fn answer_yes_copies_returns_the_link_as_followed_and_closes_the_question() {
    let mut view = asking();
    assert_eq!(
        ok(&mut view, "view.answer", json!({ "answer": "yes" })),
        json!({ "kind": "external", "url": URL })
    );
    assert_eq!(copied(), [URL]);
    let row = status(&mut view);
    assert!(row.contains(&format!("copied: {URL}")), "{row}");
    assert!(!row.contains("y/n"), "{row}");
}

#[test]
fn answer_no_returns_an_empty_object_copies_nothing_and_closes_the_question() {
    let mut view = asking();
    assert_eq!(
        ok(&mut view, "view.answer", json!({ "answer": "no" })),
        json!({})
    );
    assert_eq!(copied(), Vec::<String>::new());
    let row = status(&mut view);
    assert!(!row.contains("y/n") && !row.contains("copied:"), "{row}");
}

#[test]
fn an_answer_with_no_question_open_is_error_1002_view_no_question() {
    let mut view = viewing(URL, "ask");
    for answer in ["yes", "no"] {
        let error = dispatch(&mut view, "view.answer", json!({ "answer": answer })).unwrap_err();
        assert_eq!(error["code"], 1002, "{error}");
        assert_eq!(error["data"]["kind"], "view.no_question", "{error}");
    }
    let mut view = asking();
    ok(&mut view, "view.answer", json!({ "answer": "no" }));
    let error = dispatch(&mut view, "view.answer", json!({ "answer": "yes" })).unwrap_err();
    assert_eq!(
        error["data"]["kind"], "view.no_question",
        "one answer per question"
    );
    assert_eq!(copied(), Vec::<String>::new());
}

#[test]
fn an_answer_that_is_not_yes_or_no_is_invalid_and_leaves_the_question_open() {
    for params in [
        json!({ "answer": "maybe" }),
        json!({ "answer": "y" }),
        json!({ "answer": "Yes" }),
        json!({ "answer": true }),
        json!({}),
        json!({ "answer": "yes", "key": "y" }),
    ] {
        let mut view = asking();
        let error = dispatch(&mut view, "view.answer", params.clone()).unwrap_err();
        assert_eq!(error["code"], -32602, "{params}: {error}");
        assert_eq!(copied(), Vec::<String>::new(), "{params}");
        assert!(status(&mut view).contains("y/n"), "{params}");
    }
}

#[test]
fn answering_yes_in_a_session_with_no_clip_copy_tells_that() {
    let mut view = viewing_without_copy(URL, "ask");
    follow(&mut view);
    assert_eq!(
        ok(&mut view, "view.answer", json!({ "answer": "yes" })),
        json!({ "kind": "external", "url": URL })
    );
    let row = status(&mut view);
    assert!(row.contains("unknown command `clip.copy`"), "{row}");
}

#[test]
fn yes_to_a_question_copies_even_when_the_policy_has_since_become_command() {
    let mut view = asking();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "nav.external_open", "value": "command" }),
    );
    ok(&mut view, "view.answer", json!({ "answer": "yes" }));
    assert_eq!(copied(), [URL]);
    assert!(!status(&mut view).contains("nav.external_command"));
}

// The keys of the `ask` context.

#[test]
fn the_ask_context_is_in_effect_exactly_while_the_question_is_open() {
    let mut view = asking();
    let fed = keys(&mut view, "y");
    assert_eq!(fed["dispatched"][0]["command"], "view.answer answer=yes");
    let fed = keys(&mut view, "y");
    assert_ne!(fed["dispatched"][0]["command"], "view.answer answer=yes");
    assert_eq!(copied(), [URL], "the second y is an ordinary key");
}

#[test]
fn every_key_that_is_not_y_answers_no() {
    for key in [
        "n",
        "Y",
        "q",
        "j",
        "0",
        "5",
        "/",
        ":",
        "esc",
        "enter",
        "tab",
        "space",
        "backspace",
        "up",
        "down",
        "left",
        "right",
        "home",
        "end",
        "pgup",
        "pgdn",
        "f1",
    ] {
        let mut view = asking();
        let before = ok(&mut view, "view.info", json!({}));
        let fed = keys(&mut view, key);
        assert_eq!(
            fed["dispatched"],
            json!([{ "command": "view.answer answer=no", "result": {} }]),
            "{key}"
        );
        assert_eq!(copied(), Vec::<String>::new(), "{key}");
        let row = status(&mut view);
        assert!(
            !row.contains("y/n") && !row.contains("copied:"),
            "{key}: {row}"
        );
        assert_eq!(ok(&mut view, "view.info", json!({})), before, "{key}");
    }
}

#[test]
fn hints_type_and_hints_cancel_know_nothing_of_the_question() {
    let mut view = asking();
    for (method, params) in [
        ("hints.type", json!({ "key": "y" })),
        ("hints.cancel", json!({})),
    ] {
        let error = dispatch(&mut view, method, params).unwrap_err();
        assert_eq!(error["data"]["kind"], "hints.inactive", "{method}: {error}");
    }
    assert_eq!(copied(), Vec::<String>::new());
    assert!(
        status(&mut view).contains("y/n"),
        "the question is still open"
    );
}

// A question ends when its document is left.

#[test]
fn a_jump_to_another_document_closes_the_question_and_y_is_an_ordinary_key_again() {
    let (mut view, path) = viewing_with(&[codeless_tui::register, recording], URL, "ask");
    follow(&mut view);
    assert!(status(&mut view).contains("y/n"));
    let other = path.with_file_name("other.md");
    ok(
        &mut view,
        "nav.goto",
        json!({ "path": other.to_str().unwrap() }),
    );
    assert!(!status(&mut view).contains("y/n"), "{}", status(&mut view));
    let fed = keys(&mut view, "y");
    assert_ne!(
        fed["dispatched"][0]["command"], "view.answer answer=yes",
        "{fed}"
    );
    assert_eq!(copied(), Vec::<String>::new());
    let error = dispatch(&mut view, "view.answer", json!({ "answer": "yes" })).unwrap_err();
    assert_eq!(error["data"]["kind"], "view.no_question", "{error}");
    assert_eq!(copied(), Vec::<String>::new());
}

#[test]
fn going_back_to_the_document_does_not_bring_the_question_back() {
    let (mut view, path) = viewing_with(&[codeless_tui::register, recording], URL, "ask");
    follow(&mut view);
    let other = path.with_file_name("other.md");
    ok(
        &mut view,
        "nav.goto",
        json!({ "path": other.to_str().unwrap() }),
    );
    ok(&mut view, "nav.back", json!({}));
    assert!(!status(&mut view).contains("y/n"));
    keys(&mut view, "y");
    assert_eq!(copied(), Vec::<String>::new());
}

#[test]
fn moving_within_the_document_leaves_the_question_open() {
    let mut view = asking();
    ok(&mut view, "view.scroll", json!({ "unit": "line" }));
    assert!(status(&mut view).contains("y/n"));
    keys(&mut view, "y");
    assert_eq!(copied(), [URL]);
}

// The other policies.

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
    assert_eq!(copied(), Vec::<String>::new());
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
    let mut view = viewing_without_copy(URL, "copy");
    assert_eq!(follow(&mut view), json!({ "kind": "external", "url": URL }));
    let row = status(&mut view);
    assert!(row.contains("unknown command `clip.copy`"), "{row}");
}

#[test]
fn a_real_enter_on_an_external_link_leaves_what_the_policy_told_in_the_message_line() {
    let mut view = viewing(URL, "copy");
    keys(&mut view, "tab");
    view.sender()
        .send(Event::Key(codeless_keymap::parse("enter").unwrap()))
        .unwrap();
    view.turn().unwrap();
    assert_eq!(copied(), [URL]);
    let status = status(&mut view);
    assert!(status.contains(&format!("copied: {URL}")), "{status:?}");
}
