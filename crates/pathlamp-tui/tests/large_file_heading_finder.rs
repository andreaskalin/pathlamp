//! The finder of headings (`g t`) opened while a large file is read lists
//! the headings of the parsed document when that comes, as one opened then
//! does; what was typed in it and what was chosen stays (release 5,
//! large-file-parsed-beside-the-loop, R3).

mod large_file_common;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

fn goto(view: &mut EventLoop, line: usize) {
    ok(view, "view.goto", json!({"target": "line", "value": line}));
}

/// The heading that `enter` goes to: its line.
fn accepted(view: &mut EventLoop) -> Value {
    key(view, "enter");
    ok(view, "view.cursor", json!({}))["line"].clone()
}

/// The finder opened at `line` while the file is read, and `typed` in it, is
/// after the exchange the one of a file that was parsed at once.
#[track_caller]
fn is_as_opened_later(name: &str, text: &str, line: usize, typed: &[&str]) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    let mut parsed = at_once(&path, WIDE, Glyphs::Unicode);
    quiet(&mut parsed);
    for viewer in [&mut view, &mut parsed] {
        goto(viewer, line);
        keys(viewer, &["g", "t"]);
        keys(viewer, typed);
    }
    release(&mut view, &held);
    quiet(&mut view);
    let list = |view: &mut EventLoop| {
        let rows = rows(view);
        // The document above the list may have another line at its top.
        rows[rows.len() - 7..].to_vec()
    };
    let expected = list(&mut parsed);
    assert_eq!(list(&mut view), expected, "{name}");
    assert_eq!(accepted(&mut view), accepted(&mut parsed), "{name}");
}

/// Line 203 is in the twentieth part of the markdown.
#[test]
fn the_headings_of_markdown_come_with_the_nearest_selected() {
    is_as_opened_later("big.md", &markdown(), 203, &[]);
}

#[test]
fn what_was_typed_finds_the_headings_of_markdown() {
    is_as_opened_later(
        "big.md",
        &markdown(),
        203,
        &["P", "a", "r", "t", "space", "7"],
    );
}

/// Line 53 is in the eleventh function.
#[test]
fn the_definitions_of_source_come_with_the_nearest_selected() {
    is_as_opened_later("big.rs", &source(), 53, &[]);
}

#[test]
fn what_was_typed_finds_the_definitions_of_source() {
    is_as_opened_later("big.rs", &source(), 53, &["i", "t", "e", "m", "_", "3"]);
}

/// What the reader has chosen in the list that came is chosen still when the
/// document has done all that it does after the exchange.
#[test]
fn the_heading_chosen_stays() {
    let text = markdown();
    let (_tmp, path) = project("big.md", &text);
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    goto(&mut view, 203);
    keys(&mut view, &["g", "t"]);
    release(&mut view, &held);
    for _ in 0..2 {
        ok(
            &mut view,
            "prompt.edit",
            json!({"action": "select", "direction": "next"}),
        );
    }
    quiet(&mut view);
    let headings = text.lines().enumerate();
    let mut after = headings.filter(|(at, line)| *at >= 203 && line.starts_with("## "));
    let (second, _) = after.nth(1).unwrap();
    assert_eq!(accepted(&mut view), json!(second + 1));
}
