//! The event loop on the virtual client: one channel, commands applied
//! in arrival order, one redraw per batch, keys and direct commands on
//! the same dispatcher, synchronised output from `Caps`, and a full
//! redraw on resume.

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
    height: 4,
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
            let path = text_file(&p.text);
            let parsed = context.dispatch("doc.parse", json!({ "path": path }))?;
            context.state_mut().open(parsed, Glyphs::Unicode)?;
            Ok::<_, Error>(Empty {})
        },
    )
}

/// A text file holding `text`, in a directory of this test process.
fn text_file(text: &str) -> PathBuf {
    static FILES: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("codeless-tui-event-loop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{}.txt", FILES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, text).unwrap();
    path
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
    assert_eq!(event_loop.client().redraws().len(), 1);
    send(
        &event_loop,
        (1..=20).map(|n| command("test.show", json!({"text": n.to_string()}))),
    );
    assert_eq!(event_loop.turn().unwrap(), Turn::Continue);
    assert_eq!(event_loop.client().redraws().len(), 2);
    assert_eq!(render(&mut event_loop)[0], "20");
}

#[test]
fn commands_run_in_arrival_order() {
    let mut event_loop = started(false);
    send(
        &event_loop,
        [
            command("test.show", json!({"text": "first"})),
            command("test.show", json!({"text": "second"})),
        ],
    );
    event_loop.turn().unwrap();
    assert_eq!(render(&mut event_loop)[0], "second");
}

#[test]
fn a_command_that_changes_nothing_draws_nothing() {
    let mut event_loop = started(false);
    send(&event_loop, [command("rpc.ping", json!({}))]);
    event_loop.turn().unwrap();
    assert_eq!(event_loop.client().redraws().len(), 1);
}

#[test]
fn a_command_reply_carries_its_result_or_error() {
    let mut event_loop = started(false);
    let (reply, answer) = mpsc::channel();
    send(
        &event_loop,
        [
            Event::Command {
                method: "rpc.ping".into(),
                params: json!({}),
                reply: Some(reply.clone()),
            },
            Event::Command {
                method: "no.such".into(),
                params: json!({}),
                reply: Some(reply),
            },
        ],
    );
    event_loop.turn().unwrap();
    assert_eq!(answer.try_recv().unwrap(), Ok(json!({})));
    assert_eq!(answer.try_recv().unwrap().unwrap_err().code(), -32601);
}

#[test]
fn keys_feed_q_closes_the_session() {
    let mut event_loop = started(false);
    send(&event_loop, [command("keys.feed", json!({"keys": "q"}))]);
    assert_eq!(event_loop.turn().unwrap(), Turn::Closed);
}

#[test]
fn session_close_closes_the_session() {
    let mut event_loop = started(false);
    send(&event_loop, [command("session.close", json!({}))]);
    assert_eq!(event_loop.turn().unwrap(), Turn::Closed);
}

#[test]
fn the_q_key_closes_the_session() {
    let mut event_loop = started(false);
    send(&event_loop, [key("q")]);
    assert_eq!(event_loop.turn().unwrap(), Turn::Closed);
}

#[test]
fn run_draws_the_first_frame_and_returns_when_the_session_closes() {
    let event_loop = EventLoop::new(session(), Client::new_virtual(caps(false)), SIZE);
    send(&event_loop, [key("q")]);
    let client = event_loop.run().unwrap();
    assert_eq!(client.redraws().len(), 1);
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
    let bytes = event_loop.client().redraws().last().unwrap().bytes.clone();
    (bytes, render(&mut event_loop))
}

#[test]
fn a_command_and_the_key_bound_to_it_give_the_same_frame() {
    let direct = frame_after(command("test.show", json!({"text": "hello"})));
    let by_key = frame_after(key("x"));
    assert_eq!(direct.1[0], "hello");
    assert_eq!(direct, by_key);
}

#[test]
fn a_redraw_is_bracketed_when_caps_report_synchronised_output() {
    let mut event_loop = started(true);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    assert_eq!(event_loop.client().redraws().len(), 2);
    for redraw in event_loop.client().redraws() {
        assert!(redraw.bytes.starts_with(BEGIN), "{:?}", redraw.bytes);
        assert!(redraw.bytes.ends_with(END), "{:?}", redraw.bytes);
    }
}

#[test]
fn a_redraw_is_not_bracketed_without_synchronised_output() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    assert_eq!(event_loop.client().redraws().len(), 2);
    for redraw in event_loop.client().redraws() {
        assert!(!contains(&redraw.bytes, b"2026"), "{:?}", redraw.bytes);
    }
}

#[test]
fn a_change_redraws_only_the_lines_it_touches() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    let redraw = event_loop.client().redraws().last().unwrap();
    assert!(!redraw.full);
    // The row of the text, and the status line's position.
    assert_eq!(redraw.lines.iter().copied().collect::<Vec<_>>(), [0, 3]);
}

#[test]
fn a_resume_redraws_every_line() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    send(&event_loop, [Event::Resumed]);
    event_loop.turn().unwrap();
    let redraws = event_loop.client().redraws();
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
    let redraw = event_loop.client().redraws().last().unwrap();
    assert!(redraw.full);
    assert_eq!(redraw.lines.len(), 6);
    assert_eq!(render(&mut event_loop).len(), 6);
}

#[test]
fn a_pending_key_resolves_when_its_timeout_elapses() {
    let mut event_loop = started(false);
    send(
        &event_loop,
        [
            command(
                "keys.bind",
                json!({"context": "document", "keys": "z", "command": "test.show text=z"}),
            ),
            command(
                "keys.bind",
                json!({"context": "document", "keys": "z z", "command": "test.show text=zz"}),
            ),
            key("z"),
        ],
    );
    event_loop.turn().unwrap();
    assert!(event_loop.key_deadline().is_some());
    // Nothing else arrives: this turn waits out the timeout.
    event_loop.turn().unwrap();
    assert!(event_loop.key_deadline().is_none());
    assert_eq!(render(&mut event_loop)[0], "z");
}

#[test]
fn a_key_before_the_timeout_continues_the_sequence() {
    let mut event_loop = started(false);
    send(
        &event_loop,
        [
            command(
                "keys.bind",
                json!({"context": "document", "keys": "z", "command": "test.show text=z"}),
            ),
            command(
                "keys.bind",
                json!({"context": "document", "keys": "z z", "command": "test.show text=zz"}),
            ),
            key("z"),
            key("z"),
        ],
    );
    event_loop.turn().unwrap();
    assert!(event_loop.key_deadline().is_none());
    assert_eq!(render(&mut event_loop)[0], "zz");
}

#[test]
fn view_render_returns_the_screen_as_text_lines() {
    let mut event_loop = started(false);
    send(&event_loop, [command("test.show", json!({"text": "hi"}))]);
    event_loop.turn().unwrap();
    // The last row is the status line: no path here, the position.
    assert_eq!(
        render(&mut event_loop),
        ["hi", "", "", "           1/1 100%"]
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
