//! A document in which a table is shown as text, as too many of its cells are
//! missing, says so in the message line when it opens.

mod mouse_common;

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;

const TOLD: &str = "a table is shown as it is written: too many of its cells are missing";

/// The status line of a viewer that opened `name` with `text`.
fn status(name: &str, text: &str) -> String {
    let (_tmp, path) = file(name, text);
    last_line(&mut opened(&path))
}

fn opened(path: &std::path::Path) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 160,
        height: 20,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn last_line(view: &mut EventLoop) -> String {
    screen(view).last().unwrap().clone()
}

/// 1 000 columns, and `rows` rows of one cell.
fn wide_table(rows: usize) -> String {
    let (header, delimiter) = ("|h".repeat(1_000), "|-".repeat(1_000));
    format!("{header}\n{delimiter}\n{}", "|x\n".repeat(rows))
}

#[test]
fn a_table_shown_as_text_is_told_at_opening() {
    let last = status("wide.md", &wide_table(501));
    assert!(last.contains(TOLD), "{last}");
}

#[test]
fn nothing_is_told_when_every_table_is_one() {
    let last = status("wide.md", &wide_table(100));
    assert!(!last.contains("as it is written"), "{last}");
}

/// Such lines are code in a fence, and in a text file they are lines.
#[test]
fn nothing_is_told_where_no_table_would_be() {
    let fenced = format!("```\n{}```\n", wide_table(501));
    for (name, text) in [("code.md", fenced), ("wide.txt", wide_table(501))] {
        let last = status(name, &text);
        assert!(!last.contains("as it is written"), "{name}: {last}");
    }
}

#[test]
fn a_table_that_a_reload_makes_text_is_told() {
    let (_tmp, path) = file("wide.md", &wide_table(100));
    let mut view = opened(&path);
    std::fs::write(&path, wide_table(501)).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    let last = last_line(&mut view);
    assert!(last.contains(&format!("reloaded; {TOLD}")), "{last}");
    std::fs::write(&path, wide_table(100)).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    let last = last_line(&mut view);
    assert!(last.contains("reloaded"), "{last}");
    assert!(!last.contains("as it is written"), "{last}");
}
