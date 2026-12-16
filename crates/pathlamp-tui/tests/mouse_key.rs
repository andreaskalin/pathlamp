//! The key that toggles the mouse, `M`, on the virtual client: it calls
//! `term.mouse toggle=true`, and when the session has no mouse to toggle
//! (1004, 1006) the key does nothing observable: no message, no error on
//! the status line. Any other failure is shown like every key's. The
//! command is registered by the client binary, not here, so these
//! sessions register stand-ins that fail the way it does.

mod no_watch;

use std::path::PathBuf;

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps(mouse: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            mouse: Some(mouse),
            ..Overrides::default()
        },
    )
    .caps
}

fn refusing(registry: &mut Registry, error: fn() -> Error) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "term.mouse",
            Layer::Primitive,
            Stability::Unstable,
            "A stand-in for the client's command, failing as it does.",
        ),
        move |_: Value| Err::<Value, Error>(error()),
    )
}

fn never(registry: &mut Registry) -> Result<(), RegisterError> {
    refusing(registry, || {
        Error::unavailable("term.mouse_never", "the session does not use the mouse")
    })
}

fn no_terminal(registry: &mut Registry) -> Result<(), RegisterError> {
    refusing(registry, || {
        Error::no_client("term.no_terminal", "no terminal is entered")
    })
}

fn broken(registry: &mut Registry) -> Result<(), RegisterError> {
    refusing(registry, || {
        Error::unavailable("term.io", "the write failed")
    })
}

fn viewing(
    mouse: bool,
    extension: fn(&mut Registry) -> Result<(), RegisterError>,
) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-mouse-key-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path: PathBuf = dir.join(format!("doc-{mouse}.md"));
    std::fs::write(&path, "one\n\ntwo\n").unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register, extension]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 60,
        height: 6,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(mouse)), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.view_mut().set_path(Some("story.md".to_owned()));
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn press(event_loop: &mut EventLoop, notation: &str) {
    event_loop
        .sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
    event_loop.turn().unwrap();
}

fn status(event_loop: &mut EventLoop) -> String {
    let (reply, answer) = std::sync::mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: "view.render".into(),
            params: json!({}),
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    let rendered = answer.try_recv().unwrap().unwrap();
    let lines: Vec<String> = serde_json::from_value(rendered["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

#[test]
fn m_under_mouse_never_shows_no_mouse_and_leaves_the_status_line_alone() {
    let (mut view, _tmp) = viewing(true, never);
    let before = status(&mut view);
    press(&mut view, "M");
    assert_eq!(status(&mut view), before);
    let (mut unavailable, _tmp) = viewing(false, never);
    let before = status(&mut unavailable);
    assert!(before.contains("no mouse"), "{before:?}");
    press(&mut unavailable, "M");
    assert_eq!(status(&mut unavailable), before);
}

#[test]
fn m_without_a_terminal_shows_no_message() {
    let (mut view, _tmp) = viewing(true, no_terminal);
    let before = status(&mut view);
    press(&mut view, "M");
    assert_eq!(status(&mut view), before);
}

#[test]
fn m_failing_for_another_reason_shows_the_message_like_any_key() {
    let (mut view, _tmp) = viewing(true, broken);
    press(&mut view, "M");
    let row = status(&mut view);
    assert!(row.contains("the write failed"), "{row:?}");
}
