//! With wrapping off, the marks of a search after the terminal's size
//! changed (release 2, marks-of-a-chopped-long-line): the viewer has asked
//! only for those of the cells it showed before.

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

/// A viewer on a file with `source`, wrapping off, and the directory the
/// file is in.
fn viewer(name: &str, source: &str, size: Size) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-chopped-resize-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join(name);
    std::fs::write(&path, source).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": false }),
    );
    view.draw().unwrap();
    (view, tmp)
}

/// The screen after the terminal's size changed is right at once, without
/// a command or a key: columns that came into view, and rows.
#[test]
fn a_larger_terminal_has_the_marks_of_what_came_into_view() {
    let source = format!("{}\n", "ab ".repeat(100)).repeat(20);
    let size = Size {
        width: 20,
        height: 6,
    };
    let (mut view, _tmp) = viewer("f.txt", &source, size);
    let params = json!({ "action": "insert", "text": "b" });
    ok(&mut view, "prompt.open", json!({ "kind": "search" }));
    ok(&mut view, "prompt.edit", params);
    ok(&mut view, "prompt.accept", json!({}));
    ok(&mut view, "view.hscroll", json!({ "offset": 30 }));
    let marked = |view: &EventLoop, size: Size| {
        let rows = 1..size.height - 1;
        let cells = rows.flat_map(|y| (0..size.width).map(move |x| (x, y)));
        let reversed = |&(x, y): &(u16, u16)| view.front_end().style_at(x, y).unwrap().reverse;
        cells.filter(reversed).count()
    };
    assert_eq!(marked(&view, size), 4 * 7, "the premise");

    let size = Size {
        width: 50,
        height: 12,
    };
    view.sender().send(Event::Resize(size)).unwrap();
    view.turn().unwrap();

    assert_eq!(marked(&view, size), 10 * 17);
}
