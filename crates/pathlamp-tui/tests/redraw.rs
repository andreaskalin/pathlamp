//! `view.redraw` and the resize path, on the event loop with a virtual
//! client: every resize and every manual redraw is one full redraw.

use pathlamp_core::Session;
use pathlamp_keymap::parse;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size};
use serde_json::json;
use std::sync::mpsc;

const SIZE: Size = Size {
    width: 20,
    height: 4,
};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn started() -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    event_loop.draw().unwrap();
    event_loop
}

fn command(method: &str) -> Event {
    Event::Command {
        method: method.into(),
        params: json!({}),
        reply: None,
    }
}

fn last_bytes(event_loop: &EventLoop) -> Vec<u8> {
    event_loop
        .front_end()
        .redraws()
        .last()
        .unwrap()
        .bytes
        .clone()
}

#[test]
fn view_redraw_repaints_every_line_after_clearing() {
    let mut event_loop = started();
    event_loop.sender().send(command("view.redraw")).unwrap();
    event_loop.turn().unwrap();
    let redraws = event_loop.front_end().redraws();
    assert_eq!(redraws.len(), 2);
    let redraw = redraws.last().unwrap();
    assert!(redraw.full);
    assert_eq!(
        redraw.lines.iter().copied().collect::<Vec<_>>(),
        (0..SIZE.height).collect::<Vec<_>>()
    );
    assert!(
        redraw.bytes.windows(4).any(|w| w == b"\x1b[2J"),
        "{:?}",
        redraw.bytes
    );
}

#[test]
fn view_redraw_replies_with_an_empty_object() {
    let mut event_loop = started();
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: "view.redraw".into(),
            params: json!({}),
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    assert_eq!(answer.try_recv().unwrap().unwrap(), json!({}));
}

#[test]
fn view_redraw_without_a_client_is_1006() {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let error = session.dispatch("view.redraw", json!({})).unwrap_err();
    assert_eq!(error.code(), 1006);
    assert_eq!(error.kind(), "view.no_client");
}

#[test]
fn view_redraw_is_registered_and_complete_in_discovery() {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    assert!(
        session
            .registry()
            .commands()
            .any(|c| c.name() == "view.redraw")
    );
    let document = pathlamp_core::discovery::build(session.registry());
    assert_eq!(pathlamp_core::discovery::check_complete(&document), Ok(()));
}

#[test]
fn a_key_after_a_redraw_is_an_ordinary_key() {
    let mut event_loop = started();
    let sender = event_loop.sender();
    sender.send(command("view.redraw")).unwrap();
    sender.send(Event::Key(parse("q").unwrap())).unwrap();
    assert_eq!(event_loop.turn().unwrap(), pathlamp_tui::Turn::Closed);
}

#[test]
fn two_resizes_to_the_same_size_give_identical_bytes() {
    let mut event_loop = started();
    let size = Size {
        width: 30,
        height: 5,
    };
    let sender = event_loop.sender();
    sender.send(Event::Resize(size)).unwrap();
    event_loop.turn().unwrap();
    let first = last_bytes(&event_loop);
    sender.send(Event::Resize(size)).unwrap();
    event_loop.turn().unwrap();
    let second = last_bytes(&event_loop);
    assert!(event_loop.front_end().redraws().last().unwrap().full);
    assert_eq!(first, second);
}

#[test]
fn a_resize_to_the_current_size_still_redraws_in_full() {
    let mut event_loop = started();
    event_loop.sender().send(Event::Resize(SIZE)).unwrap();
    event_loop.turn().unwrap();
    let redraws = event_loop.front_end().redraws();
    assert_eq!(redraws.len(), 2);
    assert!(redraws[1].full);
    assert_eq!(redraws[0].bytes, redraws[1].bytes);
}

#[test]
fn a_redraw_after_a_resize_repeats_its_frame() {
    let mut event_loop = started();
    let sender = event_loop.sender();
    sender
        .send(Event::Resize(Size {
            width: 12,
            height: 3,
        }))
        .unwrap();
    event_loop.turn().unwrap();
    let resized = last_bytes(&event_loop);
    sender.send(command("view.redraw")).unwrap();
    event_loop.turn().unwrap();
    assert_eq!(last_bytes(&event_loop), resized);
}

#[test]
fn a_typed_count_does_not_keep_q_from_quitting() {
    let mut event_loop = started();
    let sender = event_loop.sender();
    sender.send(Event::Key(parse("5").unwrap())).unwrap();
    sender.send(Event::Key(parse("q").unwrap())).unwrap();
    assert_eq!(event_loop.turn().unwrap(), pathlamp_tui::Turn::Closed);
}

#[test]
fn a_typed_count_reaches_view_scroll_as_its_count() {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let result = session
        .dispatch("keys.feed", json!({"keys": "5 down"}))
        .unwrap();
    assert_eq!(
        result["dispatched"][0]["command"],
        "view.scroll count=5 unit=line"
    );
}
