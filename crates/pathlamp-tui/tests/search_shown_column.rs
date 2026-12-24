//! Guard (release 2, search-only-what-is-shown): a column cursor begun
//! with `v` stands on the match the session is at, else on the first that
//! starts on the cursor line: the view's marks are those it needs, also
//! far down and in a wrapped line.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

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

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({ "keys": keys }));
}

/// 200 lines. Three matches of `zz` on lines 3 and 150, one far along the
/// line 60, which wraps.
fn text() -> String {
    (1..=200)
        .map(|n| match n {
            3 | 150 => "ab zz cd zz ef zz\n".to_owned(),
            60 => format!("{}zz and zz\n", "word ".repeat(20)),
            _ => format!("row {n}\n"),
        })
        .collect()
}

fn searched() -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-shown-column-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("f.txt");
    std::fs::write(&path, text()).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 30,
        height: 10,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    key(&mut view, "/");
    let params = json!({ "action": "insert", "text": "zz" });
    ok(&mut view, "prompt.edit", params);
    key(&mut view, "enter");
    (view, tmp)
}

/// The line and column `v` begins the column cursor on; turned off again.
fn begun(view: &mut EventLoop) -> (u64, u64) {
    key(view, "v");
    let at = ok(view, "view.column", json!({ "enabled": true }));
    key(view, "v");
    (at["line"].as_u64().unwrap(), at["col"].as_u64().unwrap())
}

#[test]
fn v_after_n_stands_on_the_match_stepped_to() {
    let (mut view, _tmp) = searched();

    assert_eq!(begun(&mut view), (3, 4));
    key(&mut view, "n");
    assert_eq!(begun(&mut view), (3, 10));
    key(&mut view, "n");
    assert_eq!(begun(&mut view), (3, 16));
    // Down the wrapped line, and to its second match.
    key(&mut view, "n");
    assert_eq!(begun(&mut view), (60, 101));
    key(&mut view, "n");
    assert_eq!(begun(&mut view), (60, 108));
    key(&mut view, "n");
    assert_eq!(begun(&mut view), (150, 4));
    key(&mut view, "N");
    assert_eq!(begun(&mut view), (60, 108));
}

#[test]
fn v_on_another_line_stands_on_the_first_match_that_starts_on_it() {
    let (mut view, _tmp) = searched();

    ok(&mut view, "view.cursor", json!({ "line": 150 }));
    assert_eq!(begun(&mut view), (150, 4));
    ok(&mut view, "view.cursor", json!({ "line": 100 }));
    // With no match on the line, where the session is on it.
    assert_eq!(begun(&mut view), (100, 4));
}

#[test]
fn v_with_the_highlights_cleared_stands_on_the_first_character() {
    let (mut view, _tmp) = searched();
    ok(&mut view, "search.clear", json!({}));

    ok(&mut view, "view.cursor", json!({ "line": 150 }));
    assert_eq!(begun(&mut view), (150, 1));
}
