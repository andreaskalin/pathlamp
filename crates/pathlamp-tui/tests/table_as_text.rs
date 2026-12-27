//! A document that is shown as its source, as its tables miss too many cells,
//! says so in the message line.

mod mouse_common;

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;

const TOLD: &str = "shown as it is written: too many table cells are missing";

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
fn it_is_told_at_opening() {
    let last = status("wide.md", &wide_table(501));
    assert!(last.contains(TOLD), "{last}");
}

#[test]
fn nothing_is_told_when_every_table_is_one() {
    let last = status("wide.md", &wide_table(100));
    assert!(!last.contains("as it is written"), "{last}");
}

/// Lines in a fence count as the rows of a table: what is code is not known
/// without reading the whole as markdown.
#[test]
fn a_table_in_a_fence_counts_too() {
    let last = status("code.md", &format!("```\n{}```\n", wide_table(501)));
    assert!(last.contains(TOLD), "{last}");
}

/// The lines of a text file are no table, and a markdown file is its source for
/// another reason if it has every character that could stand for a mark.
#[test]
fn nothing_is_told_of_another_reason() {
    let controls: String = (1..32u8).chain([127]).map(char::from).collect();
    let marks = format!("{}a{{}}^$%;,?{controls}\n", ">".repeat(20));
    for (name, text) in [("wide.txt", wide_table(501)), ("marks.md", marks)] {
        let last = status(name, &text);
        assert!(!last.contains("as it is written"), "{name}: {last}");
    }
}

#[test]
fn it_is_told_at_a_reload() {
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

#[test]
fn it_is_told_on_going_back() {
    let (tmp, path) = file("wide.md", &wide_table(501));
    let other = tmp.path().join("other.md");
    std::fs::write(&other, "other\n").unwrap();
    let mut view = opened(&path);
    for by_key in [false, true] {
        ok(&mut view, "doc.open", json!({ "path": other }));
        // A message stays until the next key.
        key(&mut view, "j");
        let last = last_line(&mut view);
        assert!(last.contains("other.md") && !last.contains(TOLD), "{last}");
        if by_key {
            key(&mut view, "H");
        } else {
            ok(&mut view, "nav.back", json!({}));
        }
        let last = last_line(&mut view);
        assert!(last.contains("wide.md") && last.contains(TOLD), "{last}");
    }
}
