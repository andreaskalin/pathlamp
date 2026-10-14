//! The view follows the session: `doc.open` and `doc.close` through the
//! loop change what `view.render` shows, and nothing else does.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_term::{Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 30,
    height: 7,
};

/// A directory of this test, removed when dropped.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn files() -> (Dir, String, String) {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-follow-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.txt");
    let b: PathBuf = dir.join("b.txt");
    let many = (1..=40).map(|n| format!("a{n}\n")).collect::<String>();
    fs::write(&a, many).unwrap();
    fs::write(&b, "bee\n").unwrap();
    let (a, b) = (
        a.to_str().unwrap().to_owned(),
        b.to_str().unwrap().to_owned(),
    );
    (Dir(dir), a, b)
}

/// A loop on a virtual client with nothing opened, first frame drawn.
fn started() -> EventLoop {
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), SIZE);
    event_loop.draw().unwrap();
    event_loop
}

fn call(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, String> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|e| e.message().to_owned());
        }
    }
}

/// The first row of the document, below the breadcrumbs bar.
fn first_row(event_loop: &mut EventLoop) -> String {
    let result = call(event_loop, "view.render", json!({})).unwrap();
    result["lines"][1].as_str().unwrap().to_owned()
}

#[test]
fn doc_open_changes_what_view_render_shows() {
    let (_dir, a, b) = files();
    let mut event_loop = started();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    assert_eq!(first_row(&mut event_loop), "a1");
    call(&mut event_loop, "doc.open", json!({ "path": b })).unwrap();
    assert_eq!(first_row(&mut event_loop), "bee");
}

#[test]
fn opening_an_open_path_shows_it_again_at_the_top() {
    let (_dir, a, b) = files();
    let mut event_loop = started();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    call(
        &mut event_loop,
        "view.scroll",
        json!({ "unit": "line", "count": 5 }),
    )
    .unwrap();
    assert_eq!(first_row(&mut event_loop), "a6");
    call(&mut event_loop, "doc.open", json!({ "path": b })).unwrap();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    assert_eq!(first_row(&mut event_loop), "a1");
    call(
        &mut event_loop,
        "view.scroll",
        json!({ "unit": "line", "count": 5 }),
    )
    .unwrap();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    assert_eq!(first_row(&mut event_loop), "a1");
}

#[test]
fn a_command_that_keeps_the_generation_keeps_the_top() {
    let (_dir, a, _b) = files();
    let mut event_loop = started();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    call(
        &mut event_loop,
        "view.scroll",
        json!({ "unit": "line", "count": 3 }),
    )
    .unwrap();
    call(&mut event_loop, "rpc.ping", json!({})).unwrap();
    assert_eq!(first_row(&mut event_loop), "a4");
}

#[test]
fn closing_the_current_document_shows_the_next_or_nothing() {
    let (_dir, a, b) = files();
    let mut event_loop = started();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    call(&mut event_loop, "doc.open", json!({ "path": b })).unwrap();
    call(&mut event_loop, "doc.close", json!({})).unwrap();
    assert_eq!(first_row(&mut event_loop), "a1");
    call(&mut event_loop, "doc.close", json!({})).unwrap();
    assert_eq!(first_row(&mut event_loop), "");
    let info = call(&mut event_loop, "view.info", json!({})).unwrap();
    assert!(info["cursor"].is_null());
}

#[test]
fn a_view_with_no_document_is_empty_not_an_error() {
    let mut event_loop = started();
    assert_eq!(first_row(&mut event_loop), "");
}

#[test]
fn opening_only_through_doc_open_is_enough_for_the_view_commands() {
    let (_dir, a, _b) = files();
    let mut event_loop = started();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    call(&mut event_loop, "view.goto", json!({ "target": "bottom" })).unwrap();
    let info = call(&mut event_loop, "view.info", json!({})).unwrap();
    assert_eq!(info["cursor"], 40);
    assert_eq!(info["percent"], 100);
}

#[test]
fn the_view_shows_the_sessions_document_not_the_file() {
    let (_dir, a, _b) = files();
    let mut event_loop = started();
    call(&mut event_loop, "doc.open", json!({ "path": a })).unwrap();
    fs::remove_file(&a).unwrap();
    call(
        &mut event_loop,
        "view.scroll",
        json!({ "unit": "line", "count": 2 }),
    )
    .unwrap();
    assert_eq!(first_row(&mut event_loop), "a3");
    call(&mut event_loop, "rpc.ping", json!({})).unwrap();
    assert_eq!(first_row(&mut event_loop), "a3");
}
