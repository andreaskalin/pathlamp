//! Counts typed in the document are still counts after a digit became
//! a key where text is typed.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn viewing() -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-digits-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("start.md");
    let mut text = String::from("[a](a.md) [b](b.md)\n\n");
    for n in 1..=30 {
        text.push_str(&format!("paragraph {n}\n\n"));
    }
    std::fs::write(&path, text).unwrap();
    std::fs::write(dir.join("a.md"), "# a\n").unwrap();
    std::fs::write(dir.join("b.md"), "# b\n").unwrap();
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap()
}

fn feed(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({ "keys": keys }))
}

/// The text of the open prompt line.
fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

#[test]
fn counts_in_the_document_are_still_counts() {
    let mut view = viewing();
    // The first two lines walk the cursor to the scroll margin.
    feed(&mut view, "7 j");
    assert_eq!(top(&mut view), 5);
    feed(&mut view, "k");
    feed(&mut view, "k");
    feed(&mut view, "k");
    feed(&mut view, "k");
    feed(&mut view, "k");
    assert_eq!(top(&mut view), 0);
    feed(&mut view, "1 2 j");
    assert_eq!(top(&mut view), 12);
}

#[test]
fn zero_alone_is_not_a_count_and_a_count_before_a_key_without_one_is_dropped() {
    let mut view = viewing();
    // The first two lines walk the cursor to the scroll margin.
    feed(&mut view, "7 j");
    assert_eq!(top(&mut view), 5);
    feed(&mut view, "0");
    assert_eq!(
        top(&mut view),
        5,
        "`0` alone moves nothing and counts nothing"
    );
    feed(&mut view, "j");
    assert_eq!(top(&mut view), 6, "a lone `j` is one line");
}
