//! A key typed into `/` that matches everywhere costs not much more than
//! one that matches nothing (release 2, search-only-what-is-shown): the view
//! asks for the matches of its rows only, and nothing else makes the full
//! list. The key without a match is the reference, measured here: it looks
//! through the whole text too, and has the view catch up alike.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The most `.` may cost, in times the key that matches nothing.
const TIMES: u32 = 30;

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

/// The fastest of three times `key` is typed into an empty `/`, with the
/// screen after it.
fn typed(view: &mut EventLoop, key: &str) -> (Duration, String) {
    let mut shown = String::new();
    let fastest = (0..3)
        .map(|_| {
            ok(view, "keys.feed", json!({"keys": "/"}));
            let started = Instant::now();
            ok(view, "keys.feed", json!({"keys": key}));
            view.draw().unwrap();
            let elapsed = started.elapsed();
            let marked = (0..60).filter(|&x| {
                let style = view.front_end().style_at(x, 3);
                style.is_some_and(|style| style.reverse)
            });
            shown = marked.count().to_string();
            ok(view, "keys.feed", json!({"keys": "esc"}));
            elapsed
        })
        .min()
        .expect("three keys");
    (fastest, shown)
}

#[test]
fn a_dot_typed_into_the_search_prompt_costs_little_more_than_a_key_without_a_match() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-shown-key-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("big.txt");
    let source = "    let other = call(a, b, c) + 1;\n".repeat(60_000);
    std::fs::write(&path, source).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 60,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();

    let (absent, none) = typed(&mut view, "~");
    let (dot, marked) = typed(&mut view, ".");

    println!("`.` {dot:?} ({marked} cells marked), `~` {absent:?} ({none})");
    assert_eq!(none, "0", "the premise");
    assert!(
        marked.parse::<usize>().unwrap() > 30,
        "{marked} cells marked"
    );
    assert!(dot < absent * TIMES, "`.` {dot:?}, `~` {absent:?}");
}
