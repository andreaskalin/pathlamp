//! The help opened over a directory at a history entry that a collapsed
//! folder leaves without its column: Back from it shows the same screen.

mod no_watch;

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size};
use serde_json::{Value, json};

fn call(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    let command = Event::Command {
        method: method.into(),
        params,
        reply: Some(reply),
    };
    view.sender().send(command).unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// The rows drawn, without the first and the status line.
fn screen(view: &mut EventLoop) -> Vec<Value> {
    let drawn = call(view, "view.render", json!({}));
    let rows = drawn["lines"].as_array().unwrap();
    rows[1..rows.len() - 1].to_vec()
}

#[test]
fn back_from_the_help_shows_the_screen_left_after_a_look_around() {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-help-over-directory-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    std::fs::create_dir(root.join("a")).unwrap();
    for n in 1..=99 {
        std::fs::write(root.join(format!("f{n:02}")), "").unwrap();
        std::fs::write(root.join(format!("a/long-name-{n:02}")), "").unwrap();
    }
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let size = Size {
        width: 80,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    let view = &mut view;
    call(view, "dir.open", json!({ "path": root }));
    call(view, "dir.expand", json!({"path": "a"}));
    call(
        view,
        "nav.goto",
        json!({"path": root, "line": 30, "col": 8}),
    );
    call(view, "nav.goto", json!({"path": root, "line": 1}));
    call(view, "dir.collapse", json!({"path": "a"}));
    let reached = call(view, "nav.back", json!({}));
    assert_eq!(reached["pos"]["col"], 1, "its line is shorter: {reached}");
    let arrived = screen(view);
    call(view, "view.cursor", json!({"line": 45}));
    call(view, "view.cursor", json!({"line": 30}));
    let left = screen(view);
    assert_ne!(left, arrived, "the look around scrolled");

    call(view, "help.open", json!({}));
    call(view, "nav.back", json!({}));

    assert_eq!(screen(view), left);
}
