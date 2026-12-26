//! Where the label of a link hint is drawn: once, on the first cells of
//! the link, however many rows the link wraps over.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::view::render;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use ratatui::style::Modifier;
use serde_json::json;

const SIZE: Size = Size {
    width: 14,
    height: 8,
};

/// The cells of the document rows drawn as a hint label, bold and
/// reversed, as `(x, y, symbol)`.
fn labels(view: &mut EventLoop) -> Vec<(u16, u16, String)> {
    let buffer = render(view.view_mut(), SIZE);
    let mut found = Vec::new();
    for y in 1..SIZE.height - 1 {
        for x in 0..SIZE.width {
            let cell = &buffer[(x, y)];
            if cell.modifier.contains(Modifier::BOLD | Modifier::REVERSED) {
                found.push((x, y, cell.symbol().to_owned()));
            }
        }
    }
    found
}

#[test]
fn a_link_wrapped_over_rows_has_its_label_once_on_its_first_cell() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-hint-labels-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join("doc.md");
    let text = "plain\n\nxx [alpha beta gamma delta epsilon](https://example.com/w) tail\n";
    std::fs::write(&path, text).unwrap();
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    assert!(labels(&mut view).is_empty());
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: "hints.show".into(),
            params: json!({}),
            reply: Some(reply),
        })
        .unwrap();
    view.turn().unwrap();
    let shown = answer.recv().unwrap().unwrap();
    let label = shown["labels"][0]["label"].as_str().map(str::to_owned);
    let drawn = labels(&mut view);
    // The link starts after `xx ` on the third document row, and is on
    // three rows: the label is on its first cell alone.
    assert_eq!(drawn.len(), 1, "{drawn:?} {shown}");
    assert_eq!((drawn[0].0, drawn[0].1), (3, 3), "{drawn:?}");
    assert_eq!(Some(drawn[0].2.clone()), label, "{shown}");
}

/// Runs `method`, which must succeed.
fn ok(view: &mut EventLoop, method: &str, params: serde_json::Value) -> serde_json::Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    view.turn().unwrap();
    answer.recv().unwrap().unwrap()
}

/// A link of a table that starts left of the screen has its label on the
/// first of its cells right of the frozen column; one with no cell on the
/// screen has none drawn.
#[test]
fn a_link_that_starts_left_of_the_screen_has_its_label_on_its_first_cell_shown() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-hint-labels-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("doc.md");
    let link = |name: &str| format!("[{name}](https://example.com/{})", &name[..1]);
    let text = format!(
        "| k | two | three |\n|---|---|---|\n| a | {} | {} |\n",
        link("bcdefghijklmnopqrstuvw"),
        link("zyxwvutsrqponmlkjihgfe"),
    );
    std::fs::write(&path, text).unwrap();
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    ok(&mut view, "view.goto", json!({ "target": "bottom" }));
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    let row_of_a = |view: &mut EventLoop| {
        let rows = ok(view, "view.render", json!({}))["lines"].clone();
        let rows: Vec<String> = serde_json::from_value(rows).unwrap();
        rows.into_iter()
            .find(|row| row.contains('a') && row.contains('│') && !row.contains("two"))
            .unwrap()
    };
    // Unscrolled, and with the first link's start left of the screen.
    for offset in [0, 10] {
        ok(&mut view, "view.hscroll", json!({ "offset": offset }));
        let before = row_of_a(&mut view);
        let first = before
            .char_indices()
            .position(|(_, c)| matches!(c, 'b'..='w'));
        ok(&mut view, "hints.show", json!({}));
        let drawn = labels(&mut view);
        assert_eq!(drawn.len(), 1, "{drawn:?} at {offset} on {before:?}");
        assert_eq!(Some(usize::from(drawn[0].0)), first, "{before:?} {drawn:?}");
        assert_eq!(drawn[0].2, "a", "the first link's label");
        ok(&mut view, "hints.cancel", json!({}));
    }
}
