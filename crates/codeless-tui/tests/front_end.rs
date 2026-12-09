//! The core's main loop with the virtual client as its front end: one
//! redraw per batch, only the lines a change touches, keys and direct
//! commands giving the same frame, synchronised output from `Caps`, and
//! a full redraw on resume and resize. What needs only the loop is
//! tested in `codeless-core` (`tests/runtime.rs`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use codeless_keymap::parse;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Turn, ViewState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const BEGIN: &[u8] = b"\x1b[?2026h";
const END: &[u8] = b"\x1b[?2026l";
const SIZE: Size = Size {
    width: 20,
    height: 5,
};

#[derive(Deserialize, JsonSchema)]
struct ShowParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Empty {}

/// `test.show text=…`: a state-changing command whose effect is visible
/// in the frame, standing in for the view commands of later stories. It
/// opens a text file holding `text`.
fn show(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "test.show",
            Layer::View,
            Stability::Internal,
            "Shows `text` on the first line of the view.",
        ),
        |context: &mut Context<'_, ViewState>, p: ShowParams| {
            let (_tmp, path) = text_file(&p.text);
            let parsed = context.dispatch("doc.parse", json!({ "path": path }))?;
            context.state_mut().open(parsed, Glyphs::Unicode)?;
            Ok::<_, Error>(Empty {})
        },
    )
}

/// A text file holding `text`, in a directory of this test process.
fn text_file(text: &str) -> (tempfile::TempDir, PathBuf) {
    static FILES: AtomicUsize = AtomicUsize::new(0);
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-event-loop-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(format!("{}.txt", FILES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

fn caps(synchronized_output: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(synchronized_output),
            ..Overrides::default()
        },
    )
    .caps
}

fn session() -> Session {
    Session::with_extensions(&[codeless_tui::register, show])
}

/// A loop on a virtual client with the first frame drawn.
fn started(synchronized_output: bool) -> EventLoop {
    let mut event_loop = EventLoop::new(
        session(),
        Client::new_virtual(caps(synchronized_output)),
        SIZE,
    );
    event_loop.draw().unwrap();
    event_loop
}

fn command(method: &str, params: Value) -> Event {
    Event::Command {
        method: method.into(),
        params,
        reply: None,
    }
}

fn key(notation: &str) -> Event {
    Event::Key(parse(notation).unwrap())
}

fn send(event_loop: &EventLoop, events: impl IntoIterator<Item = Event>) {
    let sender = event_loop.sender();
    for event in events {
        sender.send(event).unwrap();
    }
}

/// `view.render` through the loop, as a client would call it.
fn render(event_loop: &mut EventLoop) -> Vec<String> {
    let (reply, answer) = mpsc::channel();
    send(
        event_loop,
        [Event::Command {
            method: "view.render".into(),
            params: json!({}),
            reply: Some(reply),
        }],
    );
    event_loop.turn().unwrap();
    let result = answer.try_recv().unwrap().unwrap();
    serde_json::from_value(result["lines"].clone()).unwrap()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn twenty_commands_between_two_frames_give_one_redraw() {
    let mut event_loop = started(false);
    assert_eq!(event_loop.front_end().redraws().len(), 1);
    send(
        &event_loop,
        (1..=20).map(|n| command("test.show", json!({"text": n.to_string()}))),
    );
    assert_eq!(event_loop.turn().unwrap(), Turn::Continue);
    assert_eq!(event_loop.front_end().redraws().len(), 2);
    assert_eq!(render(&mut event_loop)[1], "20");
}

#[test]
fn a_command_that_changes_nothing_draws_nothing() {
    let mut event_loop = started(false);
    send(&event_loop, [command("rpc.ping", json!({}))]);
    event_loop.turn().unwrap();
    assert_eq!(event_loop.front_end().redraws().len(), 1);
}

/// The frame after `event`, on a fresh loop with `x` bound to
/// `test.show text=hello` in the user layer: the redraw's bytes and
/// `view.render`.
fn frame_after(event: Event) -> (Vec<u8>, Vec<String>) {
    let mut event_loop = started(true);
    send(
        &event_loop,
        [command(
            "keys.bind",
            json!({"context": "document", "keys": "x", "command": "test.show text=hello"}),
        )],
    );
    event_loop.turn().unwrap();
    send(&event_loop, [event]);
    event_loop.turn().unwrap();
    let bytes = event_loop
        .front_end()
        .redraws()
        .last()
        .unwrap()
        .bytes
        .clone();
    (bytes, render(&mut event_loop))
}

#[test]
fn a_command_and_the_key_bound_to_it_give_the_same_frame() {
    let direct = frame_after(command("test.show", json!({"text": "hello"})));
    let by_key = frame_after(key("x"));
    assert_eq!(direct.1[1], "hello");
    assert_eq!(direct, by_key);
}

#[test]
fn a_redraw_is_bracketed_when_caps_report_synchronised_output() {
    let mut event_loop = started(true);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    assert_eq!(event_loop.front_end().redraws().len(), 2);
    for redraw in event_loop.front_end().redraws() {
        assert!(redraw.bytes.starts_with(BEGIN), "{:?}", redraw.bytes);
        assert!(redraw.bytes.ends_with(END), "{:?}", redraw.bytes);
    }
}

#[test]
fn a_redraw_is_not_bracketed_without_synchronised_output() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    assert_eq!(event_loop.front_end().redraws().len(), 2);
    for redraw in event_loop.front_end().redraws() {
        assert!(!contains(&redraw.bytes, b"2026"), "{:?}", redraw.bytes);
    }
}

#[test]
fn a_change_redraws_only_the_lines_it_touches() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    let redraw = event_loop.front_end().redraws().last().unwrap();
    assert!(!redraw.full);
    // The first row of the text (below the breadcrumbs bar), and the
    // status line's position.
    assert_eq!(redraw.lines.iter().copied().collect::<Vec<_>>(), [1, 4]);
}

#[test]
fn a_resume_redraws_every_line() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    send(&event_loop, [Event::Resumed]);
    event_loop.turn().unwrap();
    let redraws = event_loop.front_end().redraws();
    assert_eq!(redraws.len(), 3);
    let redraw = redraws.last().unwrap();
    assert!(redraw.full);
    assert_eq!(
        redraw.lines.iter().copied().collect::<Vec<_>>(),
        (0..SIZE.height).collect::<Vec<_>>()
    );
    assert!(contains(&redraw.bytes, b"\x1b[2J"), "{:?}", redraw.bytes);
    assert!(contains(&redraw.bytes, b"hi"), "{:?}", redraw.bytes);
}

#[test]
fn a_resize_redraws_every_line_at_the_new_size() {
    let mut event_loop = started(false);
    let size = Size {
        width: 10,
        height: 6,
    };
    send(&event_loop, [Event::Resize(size)]);
    event_loop.turn().unwrap();
    let redraw = event_loop.front_end().redraws().last().unwrap();
    assert!(redraw.full);
    assert_eq!(redraw.lines.len(), 6);
    assert_eq!(render(&mut event_loop).len(), 6);
}

#[test]
fn view_render_returns_the_screen_as_text_lines() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    // The first row is the breadcrumbs bar, empty here: the document was
    // not opened in the session. The last is the status line: no path
    // here, the position.
    assert_eq!(
        render(&mut event_loop),
        ["", "hi", "", "", "           1/1 100%"]
    );
}

#[test]
fn view_render_without_a_client_is_1006() {
    let mut session = session();
    let error = session.dispatch("view.render", json!({})).unwrap_err();
    assert_eq!(error.code(), 1006);
    assert_eq!(error.kind(), "view.no_client");
}

#[test]
fn the_view_commands_are_complete_in_discovery() {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let document = codeless_core::discovery::build(session.registry());
    assert_eq!(codeless_core::discovery::check_complete(&document), Ok(()));
    assert!(
        session
            .registry()
            .commands()
            .any(|c| c.name() == "view.render")
    );
}
