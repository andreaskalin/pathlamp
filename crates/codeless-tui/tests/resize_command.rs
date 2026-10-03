//! `view.resize`, dispatched on the event loop with a virtual client.

use codeless_core::Session;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size};
use serde_json::{Value, json};
use std::sync::mpsc;

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn started() -> EventLoop {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 20,
        height: 4,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop.draw().unwrap();
    event_loop
}

fn call(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, result) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    result.recv().unwrap().unwrap()
}

#[test]
fn view_resize_sets_the_size_view_info_reports_and_view_render_has_that_many_rows() {
    let mut event_loop = started();
    call(
        &mut event_loop,
        "view.resize",
        json!({"width": 80, "height": 24}),
    );
    let info = call(&mut event_loop, "view.info", json!({}));
    assert_eq!(info["size"], json!({"cols": 80, "rows": 24}));
    let render = call(&mut event_loop, "view.render", json!({}));
    assert_eq!(render["lines"].as_array().unwrap().len(), 24);
}

#[test]
fn view_resize_to_the_same_size_still_redraws_in_full() {
    let mut event_loop = started();
    let before = event_loop.front_end().redraws().len();
    call(
        &mut event_loop,
        "view.resize",
        json!({"width": 20, "height": 4}),
    );
    let redraws = event_loop.front_end().redraws();
    assert_eq!(redraws.len(), before + 1);
    assert!(redraws.last().unwrap().full);
}

#[test]
fn view_resize_rejects_a_size_of_zero() {
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session
        .state_mut::<codeless_tui::ViewState>()
        .unwrap()
        .attach(Size {
            width: 5,
            height: 5,
        });
    for params in [
        json!({"width": 0, "height": 5}),
        json!({"width": 5, "height": 0}),
    ] {
        let error = session.dispatch("view.resize", params).unwrap_err();
        assert_eq!(error.code(), -32602);
        assert_eq!(error.kind(), "view.bad_size");
    }
}

#[test]
fn view_resize_without_a_client_is_1006() {
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    let error = session
        .dispatch("view.resize", json!({"width": 80, "height": 24}))
        .unwrap_err();
    assert_eq!(error.code(), 1006);
    assert_eq!(error.kind(), "view.no_client");
}
