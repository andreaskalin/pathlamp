//! `sel.yank` at its edges: a session with no `clip.copy`, a link whose
//! target does not exist, a path that cannot be handed over as it is,
//! and the message line of a yank that no key made.
//!
//! `clip.copy` is a stand-in that records its `text`, as in `yank.rs`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::command::{CommandSpec, Layer, RegisterError, Registry, Stability};
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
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
    truncated: bool,
}

fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            COPIED.with(|copied| copied.borrow_mut().push(params.text.clone()));
            Ok(Sent {
                bytes: params.text.len(),
                truncated: false,
            })
        },
    )
}

fn copied() -> Vec<String> {
    COPIED.with(|copied| copied.borrow().clone())
}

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

fn dir() -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-yank-edges-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn viewing_at(path: &Path, clip: bool) -> EventLoop {
    COPIED.with(|copied| copied.borrow_mut().clear());
    let session = if clip {
        Session::with_extensions(&[codeless_tui::register, stand_in_clip_copy])
    } else {
        Session::with_extensions(&[codeless_tui::register])
    };
    let size = Size {
        width: 200,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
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

fn yank(view: &mut EventLoop, target: &str) -> Result<Value, Value> {
    dispatch(view, "sel.yank", json!({"target": target}))
}

fn status(view: &mut EventLoop) -> String {
    let rendered = dispatch(view, "view.render", json!({})).unwrap();
    let lines: Vec<String> = serde_json::from_value(rendered["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

const WORDS: &str = "alpha beta gamma delta\n\nsecond line here\n";

#[test]
fn without_a_clip_copy_the_yank_is_the_unknown_command_error_and_the_selection_stays() {
    let path = dir().join("doc.md");
    std::fs::write(&path, WORDS).unwrap();
    let mut view = viewing_at(&path, false);
    let range = json!({"start": {"offset": 0}, "end": {"offset": 16}});
    dispatch(&mut view, "sel.set", json!({"range": range})).unwrap();
    let error = yank(&mut view, "selection").unwrap_err();
    assert_eq!(error["code"], -32601, "{error}");
    assert!(
        error["message"].as_str().unwrap().contains("clip.copy"),
        "{error}"
    );
    let kept = dispatch(&mut view, "sel.get", json!({})).unwrap();
    assert_eq!(kept["text"], "alpha beta gamma");
}

#[test]
fn a_yank_that_no_key_made_says_how_many_bytes_were_copied_in_the_message_line() {
    let path = dir().join("doc.md");
    std::fs::write(&path, WORDS).unwrap();
    let mut view = viewing_at(&path, true);
    dispatch(&mut view, "view.cursor", json!({"line": 3})).unwrap();
    yank(&mut view, "line").unwrap();
    assert_eq!(copied(), ["second line here"]);
    assert!(
        status(&mut view).contains("copied 16 bytes"),
        "{:?}",
        status(&mut view)
    );
}

fn focus_first_link(view: &mut EventLoop) {
    let _ = dispatch(
        view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
}

#[test]
fn a_link_to_a_file_that_does_not_exist_is_1001_and_copies_nothing() {
    let path = dir().join("start.md");
    std::fs::write(&path, "[gone](missing.md)\n").unwrap();
    let mut view = viewing_at(&path, true);
    focus_first_link(&mut view);
    let error = yank(&mut view, "link").unwrap_err();
    assert_eq!(error["code"], 1001, "{error}");
    assert!(copied().is_empty());
}

#[test]
fn a_link_to_a_file_whose_name_holds_a_control_character_is_refused_not_cleaned() {
    let dir = dir();
    std::fs::write(dir.join("a\u{7}b.md"), "# a\n").unwrap();
    let path = dir.join("start.md");
    std::fs::write(&path, "[x](<a\u{7}b.md>)\n").unwrap();
    let mut view = viewing_at(&path, true);
    focus_first_link(&mut view);
    let error = yank(&mut view, "link").unwrap_err();
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "sel.unsafe_text");
    assert!(copied().is_empty());
}

#[test]
fn the_location_of_a_file_whose_name_holds_a_line_feed_is_refused_not_cleaned() {
    let path = dir().join("two\nlines.txt");
    std::fs::write(&path, "one\n").unwrap();
    let mut view = viewing_at(&path, true);
    let error = yank(&mut view, "location").unwrap_err();
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "sel.unsafe_text");
    assert!(
        !error["message"].as_str().unwrap().contains('\n'),
        "the refusal does not repeat the character: {error}"
    );
    assert!(copied().is_empty());
}

#[test]
fn a_key_that_yanks_leaves_the_byte_count_in_the_message_line() {
    let path = dir().join("doc.md");
    std::fs::write(&path, WORDS).unwrap();
    let mut view = viewing_at(&path, true);
    dispatch(&mut view, "view.cursor", json!({"line": 3})).unwrap();
    view.sender()
        .send(Event::Key(codeless_keymap::parse("Y").unwrap()))
        .unwrap();
    view.turn().unwrap();
    assert_eq!(copied(), ["second line here"]);
    assert!(
        status(&mut view).contains("copied 16 bytes"),
        "{:?}",
        status(&mut view)
    );
}
