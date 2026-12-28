//! While the document area waits for the rows of a large file of data,
//! the status line says `formatting…` (P128), on the virtual client, on
//! the drawn screen. The job is held with `Session::hold_formatting`.

mod formatting_word_common;

use formatting_word_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::json;

const WORD: &str = "formatting…";

#[track_caller]
fn says_it(view: &mut EventLoop) {
    let row = status(view);
    assert!(row.contains(WORD), "no {WORD:?}: {row:?}");
    assert!(!row.contains("formatted"), "{row:?}");
}

#[track_caller]
fn has_the_rows(view: &mut EventLoop) {
    let row = status(view);
    assert!(!row.contains("formatting"), "{row:?}");
    assert!(row.contains("formatted"), "{row:?}");
}

/// `format.auto` asked: from the first screen until the rows are there.
fn said_from_the_start(name: &str, text: &str) {
    let (_tmp, path) = project(name, text);
    let (mut view, gate) = held(&path, WIDE, Glyphs::Unicode, true);
    says_it(&mut view);
    gate.wait_arrived(1);
    says_it(&mut view);
    release(&mut view, &gate);
    has_the_rows(&mut view);
}

/// The key `=` asked; pressed again, nothing is awaited any more.
fn said_after_the_key(name: &str, text: &str) {
    let (_tmp, path) = project(name, text);
    let (mut view, gate) = held(&path, WIDE, Glyphs::Unicode, false);
    assert!(!status(&mut view).contains("formatting"));
    key(&mut view, "=");
    says_it(&mut view);
    key(&mut view, "=");
    let row = status(&mut view);
    assert!(!row.contains("formatting"), "{row:?}");
    key(&mut view, "=");
    says_it(&mut view);
    release(&mut view, &gate);
    has_the_rows(&mut view);
}

#[test]
fn a_large_json_file_says_formatting_until_its_rows_are_there() {
    said_from_the_start("big.json", &large_json());
}

#[test]
fn a_large_json_file_says_formatting_after_the_key() {
    said_after_the_key("big.json", &large_json());
}

#[test]
fn a_large_xml_file_says_formatting_until_its_rows_are_there() {
    said_from_the_start("big.xml", &large_xml());
}

#[test]
fn a_large_xml_file_says_formatting_after_the_key() {
    said_after_the_key("big.xml", &large_xml());
}

#[test]
fn a_reload_of_a_formatted_file_says_formatting_and_not_formatted() {
    let text = large_json();
    let (_tmp, path) = project("big.json", &text);
    let (mut view, gate) = held(&path, WIDE, Glyphs::Unicode, true);
    release(&mut view, &gate);
    has_the_rows(&mut view);
    gate.close();
    std::fs::write(&path, format!("{text}\n")).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    says_it(&mut view);
    release(&mut view, &gate);
    has_the_rows(&mut view);
}

#[test]
fn another_document_does_not_say_it_and_the_first_one_does_on_return() {
    let (tmp, path) = project("big.json", &large_json());
    let (mut view, gate) = held(&path, WIDE, Glyphs::Unicode, true);
    says_it(&mut view);
    let other = tmp.path().join("other.md");
    ok(&mut view, "doc.open", json!({"path": other}));
    let row = status(&mut view);
    assert!(!row.contains("formatting"), "{row:?}");
    ok(&mut view, "nav.back", json!({}));
    says_it(&mut view);
    release(&mut view, &gate);
    has_the_rows(&mut view);
}

#[test]
fn the_ascii_glyph_set_says_formatting_with_three_dots() {
    let (_tmp, path) = project("big.json", &large_json());
    let (mut view, gate) = held(&path, WIDE, Glyphs::Ascii, true);
    let row = status(&mut view);
    assert!(row.contains("formatting...  "), "{row:?}");
    assert!(!row.contains('…'), "{row:?}");
    release(&mut view, &gate);
    has_the_rows(&mut view);
}
