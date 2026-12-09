//! A code block indented inside a list item is drawn with its code, and
//! selecting its range gives the whole code: through `view.render`,
//! `doc.blocks` and `sel.set` / `sel.get`.

use std::path::PathBuf;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const MD: &str = "1. a\n\n        printf x; cat -v\n        two\n\n2. b\n";

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn temp_file(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-list-code-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

fn viewing() -> (EventLoop, String, tempfile::TempDir) {
    let (tmp, path) = temp_file(MD);
    let path = path.to_str().unwrap().to_owned();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 14,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop.open(&path, Glyphs::Unicode).unwrap();
    event_loop.draw().unwrap();
    (event_loop, path, tmp)
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap();
        }
    }
}

#[test]
fn view_render_shows_the_code_in_the_box() {
    let (mut event_loop, _, _tmp) = viewing();
    let lines = ok(&mut event_loop, "view.render", json!({}))["lines"].to_string();
    assert!(lines.contains(" printf x; cat -v"), "{lines}");
    assert!(lines.contains("two"), "{lines}");
}

#[test]
fn selecting_the_block_gives_its_whole_code() {
    let (mut event_loop, path, _tmp) = viewing();
    let blocks = ok(&mut event_loop, "doc.blocks", json!({"path": path}));
    let text = serde_json::to_string(&blocks).unwrap();
    let start = MD.find("printf").unwrap() - 1;
    let end = MD.find("two").unwrap() + 3;
    assert!(
        text.contains(&format!("\"offset\":{end}")),
        "block ends at {end}: {text}"
    );
    ok(
        &mut event_loop,
        "sel.set",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    );
    let got = ok(&mut event_loop, "sel.get", json!({}));
    assert_eq!(got["text"], " printf x; cat -v\n        two");
}
