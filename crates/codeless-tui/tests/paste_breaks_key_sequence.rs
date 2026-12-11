//! A terminal paste ends a half-typed key sequence (release 2,
//! paste-into-prompt): `g`, a paste, `g` is not `g g`, and the status
//! line no longer shows the `g`.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of
//! document and the status line.

use std::sync::mpsc;

use codeless_core::Session;
use codeless_keymap::parse;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing, input};
use crossterm::event::Event as TermEvent;
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing() -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-paste-breaks-keys-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("start.md");
    let text: String = (1..=30).map(|n| format!("paragraph {n}\n\n")).collect();
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, tmp)
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// Sends `key` as the input thread does, and turns the loop once.
fn key(view: &mut EventLoop, key: &str) {
    view.sender().send(Event::Key(parse(key).unwrap())).unwrap();
    view.turn().unwrap();
}

/// Sends a paste as the input thread does, and turns the loop once.
fn paste(view: &mut EventLoop, text: &str) {
    let event = input::event(TermEvent::Paste(text.to_owned())).expect("a paste is an event");
    view.sender().send(event).unwrap();
    view.turn().unwrap();
}

fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

fn last_row(view: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.last().unwrap().to_owned()
}

#[test]
fn g_then_a_paste_then_g_is_not_g_g() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "G");
    let bottom = top(&mut view);
    assert!(bottom > 0);
    key(&mut view, "g");
    assert_eq!(view.session_mut().pending_keys(), "g");
    paste(&mut view, "text");
    assert_eq!(view.session_mut().pending_keys(), "");
    assert!(
        !last_row(&mut view).contains(" g "),
        "{:?}",
        last_row(&mut view)
    );
    key(&mut view, "g");
    assert_eq!(top(&mut view), bottom, "`g g` did not run");
    assert_eq!(view.session_mut().pending_keys(), "g");
}

/// Release 2, paste-too-long-said: a paste the decoder cut ends a
/// half-typed key sequence too, and with no prompt open it changes
/// nothing else.
#[test]
fn g_then_a_cut_paste_then_g_is_not_g_g() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "G");
    let bottom = top(&mut view);
    key(&mut view, "g");
    let event = input::loop_event(codeless_term::input::Input::PasteCut("text".into()))
        .expect("a cut paste is an event");
    view.sender().send(event).unwrap();
    view.turn().unwrap();
    assert_eq!(view.session_mut().pending_keys(), "");
    assert!(!last_row(&mut view).contains("cut"));
    key(&mut view, "g");
    assert_eq!(top(&mut view), bottom, "`g g` did not run");
}
