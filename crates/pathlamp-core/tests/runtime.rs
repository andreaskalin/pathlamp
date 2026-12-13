//! The main loop with a fake front end: keys, commands and request
//! lines through one channel, one present per batch, `session.close`
//! ending the loop, the pending-key timeout, and replies nobody waits
//! for.

use std::io;
use std::sync::mpsc;
use std::thread;

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_core::Session;
use pathlamp_core::runtime::{Event, FrontEnd, Runtime, Turn};
use pathlamp_core::wire::handle_line;
use pathlamp_keymap::parse;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What `test.mark` ran with, in order.
#[derive(Default)]
struct Marks(Vec<String>);

#[derive(Deserialize, JsonSchema)]
struct MarkParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct MarkResult {
    marks: usize,
}

/// `test.mark text=…`: records `text`, returns how many marks there are.
fn mark(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Marks::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "test.mark",
            Layer::Primitive,
            Stability::Internal,
            "Records `text`.",
        ),
        |context: &mut Context<'_, Marks>, p: MarkParams| {
            let marks = &mut context.state_mut().0;
            marks.push(p.text);
            Ok::<_, Error>(MarkResult { marks: marks.len() })
        },
    )
}

/// A size a front end is told; the loop only passes it through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FakeSize(u32);

/// One frame of the fake front end.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Frame {
    full: bool,
    marks: Vec<String>,
    size: Option<FakeSize>,
}

#[derive(Default)]
struct Fake {
    size: Option<FakeSize>,
    frames: Vec<Frame>,
    /// Ask for a full redraw after the next dispatch.
    redraw_requested: bool,
}

impl FrontEnd for Fake {
    type Size = FakeSize;

    fn resize(&mut self, _: &mut Session, size: FakeSize) {
        self.size = Some(size);
    }

    fn dispatched(&mut self, _: &mut Session) -> bool {
        std::mem::take(&mut self.redraw_requested)
    }

    fn present(&mut self, session: &mut Session, full: bool) -> io::Result<()> {
        let marks = session.state_mut::<Marks>().unwrap().0.clone();
        self.frames.push(Frame {
            full,
            marks,
            size: self.size,
        });
        Ok(())
    }
}

type Loop = Runtime<Fake>;

fn started() -> Loop {
    let mut runtime = Runtime::new(
        Session::with_extensions(&[mark]),
        Fake::default(),
        FakeSize(1),
    );
    runtime.draw().unwrap();
    runtime
}

fn command(method: &str, params: Value) -> Event<FakeSize> {
    Event::Command {
        method: method.into(),
        params,
        reply: None,
    }
}

fn mark_command(text: &str) -> Event<FakeSize> {
    command("test.mark", json!({ "text": text }))
}

fn key(notation: &str) -> Event<FakeSize> {
    Event::Key(parse(notation).unwrap())
}

fn bind(keys: &str, command: &str) -> Event<FakeSize> {
    self::command(
        "keys.bind",
        json!({"context": "document", "keys": keys, "command": command}),
    )
}

fn send(runtime: &Loop, events: impl IntoIterator<Item = Event<FakeSize>>) {
    let sender = runtime.sender();
    for event in events {
        sender.send(event).unwrap();
    }
}

fn marks(runtime: &Loop) -> Vec<String> {
    runtime.front_end().frames.last().unwrap().marks.clone()
}

#[test]
fn new_tells_the_front_end_its_size_and_draw_presents_in_full() {
    let runtime = started();
    assert_eq!(
        runtime.front_end().frames,
        [Frame {
            full: true,
            marks: vec![],
            size: Some(FakeSize(1)),
        }]
    );
}

#[test]
fn a_key_event_dispatches_its_binding() {
    let mut runtime = started();
    send(&runtime, [bind("x", "test.mark text=keyed"), key("x")]);
    assert_eq!(runtime.turn().unwrap(), Turn::Continue);
    assert_eq!(marks(&runtime), ["keyed"]);
}

#[test]
fn a_command_events_result_reaches_its_reply_channel() {
    let mut runtime = started();
    let (reply, answer) = mpsc::channel();
    send(
        &runtime,
        [
            Event::Command {
                method: "test.mark".into(),
                params: json!({"text": "a"}),
                reply: Some(reply.clone()),
            },
            Event::Command {
                method: "no.such".into(),
                params: json!({}),
                reply: Some(reply),
            },
        ],
    );
    runtime.turn().unwrap();
    assert_eq!(answer.try_recv().unwrap(), Ok(json!({"marks": 1})));
    assert_eq!(answer.try_recv().unwrap().unwrap_err().code(), -32601);
}

#[test]
fn many_events_between_two_frames_give_one_present_in_arrival_order() {
    let mut runtime = started();
    send(&runtime, (1..=20).map(|n| mark_command(&n.to_string())));
    runtime.turn().unwrap();
    let frames = &runtime.front_end().frames;
    assert_eq!(frames.len(), 2);
    assert!(!frames[1].full);
    let expected: Vec<String> = (1..=20).map(|n| n.to_string()).collect();
    assert_eq!(frames[1].marks, expected);
}

#[test]
fn session_close_ends_the_loop_after_the_batch_in_hand() {
    let mut runtime = started();
    let (reply, answer) = mpsc::channel();
    send(
        &runtime,
        [
            command("session.close", json!({})),
            Event::Command {
                method: "test.mark".into(),
                params: json!({"text": "after"}),
                reply: Some(reply),
            },
        ],
    );
    assert_eq!(runtime.turn().unwrap(), Turn::Closed);
    // The batch in hand ran; nothing was presented after the close.
    assert_eq!(answer.try_recv().unwrap(), Ok(json!({"marks": 1})));
    assert_eq!(runtime.front_end().frames.len(), 1);
}

#[test]
fn the_q_key_closes_the_session() {
    let mut runtime = started();
    send(&runtime, [key("q")]);
    assert_eq!(runtime.turn().unwrap(), Turn::Closed);
}

#[test]
fn keys_feed_q_closes_the_session() {
    let mut runtime = started();
    send(&runtime, [command("keys.feed", json!({"keys": "q"}))]);
    assert_eq!(runtime.turn().unwrap(), Turn::Closed);
}

#[test]
fn run_draws_the_first_frame_and_returns_the_front_end_when_closed() {
    let runtime = Runtime::new(
        Session::with_extensions(&[mark]),
        Fake::default(),
        FakeSize(1),
    );
    send(&runtime, [mark_command("a"), key("q")]);
    let fake = runtime.run().unwrap();
    assert_eq!(fake.frames.len(), 1);
}

#[test]
fn a_pending_key_sequence_runs_its_binding_when_the_timeout_elapses() {
    let mut runtime = started();
    send(
        &runtime,
        [
            bind("z", "test.mark text=z"),
            bind("z z", "test.mark text=zz"),
            key("z"),
        ],
    );
    runtime.turn().unwrap();
    assert!(runtime.key_deadline().is_some());
    // Nothing else arrives: this turn waits out the timeout.
    runtime.turn().unwrap();
    assert!(runtime.key_deadline().is_none());
    assert_eq!(marks(&runtime), ["z"]);
}

#[test]
fn a_key_before_the_timeout_continues_the_sequence() {
    let mut runtime = started();
    send(
        &runtime,
        [
            bind("z", "test.mark text=z"),
            bind("z z", "test.mark text=zz"),
            key("z"),
            key("z"),
        ],
    );
    runtime.turn().unwrap();
    assert!(runtime.key_deadline().is_none());
    assert_eq!(marks(&runtime), ["zz"]);
}

#[test]
fn a_resize_passes_the_size_through_and_presents_in_full() {
    let mut runtime = started();
    send(&runtime, [Event::Resize(FakeSize(7))]);
    runtime.turn().unwrap();
    let frame = runtime.front_end().frames.last().unwrap();
    assert!(frame.full);
    assert_eq!(frame.size, Some(FakeSize(7)));
}

#[test]
fn a_resume_presents_in_full() {
    let mut runtime = started();
    send(&runtime, [Event::Resumed]);
    runtime.turn().unwrap();
    assert_eq!(runtime.front_end().frames.len(), 2);
    assert!(runtime.front_end().frames[1].full);
}

#[test]
fn a_front_end_asking_for_a_redraw_after_a_dispatch_gets_a_full_one() {
    let mut runtime = started();
    runtime.front_end_mut().redraw_requested = true;
    send(&runtime, [mark_command("a")]);
    runtime.turn().unwrap();
    assert!(runtime.front_end().frames[1].full);
}

/// Sends `line` from another thread and waits for what comes back:
/// the response line, or `None` when the loop sent nothing.
fn line_from_a_thread(runtime: &mut Loop, line: &str) -> Option<String> {
    let sender = runtime.sender();
    let (reply, answer) = mpsc::channel();
    let line = line.to_owned();
    thread::spawn(move || {
        sender.send(Event::Line { line, reply }).unwrap();
    })
    .join()
    .unwrap();
    runtime.turn().unwrap();
    // The loop dropped its end of the reply channel after the turn.
    answer.recv().ok()
}

#[test]
fn a_request_line_gets_the_response_handle_line_gives() {
    let line = r#"{"jsonrpc":"2.0","id":7,"method":"test.mark","params":{"text":"a"}}"#;
    let expected = handle_line(&mut Session::with_extensions(&[mark]), line);
    assert!(expected.is_some());
    let mut runtime = started();
    assert_eq!(line_from_a_thread(&mut runtime, line), expected);
    assert_eq!(marks(&runtime), ["a"]);
}

#[test]
fn a_batch_line_gets_a_batch_response_in_order() {
    let line = r#"[
        {"jsonrpc":"2.0","id":1,"method":"test.mark","params":{"text":"a"}},
        {"jsonrpc":"2.0","method":"test.mark","params":{"text":"b"}},
        {"jsonrpc":"2.0","id":"c","method":"test.mark","params":{"text":"c"}}
    ]"#
    .replace('\n', "");
    let mut runtime = started();
    let response: Value =
        serde_json::from_str(&line_from_a_thread(&mut runtime, &line).unwrap()).unwrap();
    assert_eq!(
        response,
        json!([
            {"jsonrpc": "2.0", "id": 1, "result": {"marks": 1}},
            {"jsonrpc": "2.0", "id": "c", "result": {"marks": 3}},
        ])
    );
}

#[test]
fn a_notification_gets_no_response_and_the_loop_goes_on() {
    let mut runtime = started();
    let line = r#"{"jsonrpc":"2.0","method":"test.mark","params":{"text":"a"}}"#;
    assert_eq!(line_from_a_thread(&mut runtime, line), None);
    send(&runtime, [mark_command("b")]);
    assert_eq!(runtime.turn().unwrap(), Turn::Continue);
    assert_eq!(marks(&runtime), ["a", "b"]);
}

#[test]
fn a_line_that_closes_the_session_gets_its_response_before_the_loop_ends() {
    let mut runtime = started();
    let (reply, answer) = mpsc::channel();
    send(
        &runtime,
        [Event::Line {
            line: r#"{"jsonrpc":"2.0","id":1,"method":"session.close"}"#.into(),
            reply,
        }],
    );
    assert_eq!(runtime.turn().unwrap(), Turn::Closed);
    let response: Value = serde_json::from_str(&answer.try_recv().unwrap()).unwrap();
    assert_eq!(response["id"], 1);
    assert!(response.get("result").is_some(), "{response}");
}

#[test]
fn a_dropped_reply_receiver_does_not_stop_the_loop() {
    let mut runtime = started();
    let (command_reply, command_answer) = mpsc::channel();
    let (line_reply, line_answer) = mpsc::channel();
    drop(command_answer);
    drop(line_answer);
    send(
        &runtime,
        [
            Event::Command {
                method: "test.mark".into(),
                params: json!({"text": "a"}),
                reply: Some(command_reply),
            },
            Event::Line {
                line: r#"{"jsonrpc":"2.0","id":1,"method":"test.mark","params":{"text":"b"}}"#
                    .into(),
                reply: line_reply,
            },
            mark_command("c"),
        ],
    );
    assert_eq!(runtime.turn().unwrap(), Turn::Continue);
    assert_eq!(marks(&runtime), ["a", "b", "c"]);
}

#[test]
fn a_sender_outliving_the_loop_does_not_panic() {
    let runtime = started();
    let sender = runtime.sender();
    drop(runtime);
    assert!(sender.send(mark_command("late")).is_err());
}
