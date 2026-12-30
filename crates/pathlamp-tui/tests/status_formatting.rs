//! While the document area waits for the rows of a large file of data,
//! the status line says `formatting…` (P128), on the virtual client, on
//! the drawn screen. The job is held with `Session::hold_formatting`.

mod formatting_word_common;

use formatting_word_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{EventLoop, Size};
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
    read_whole(&mut view);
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

/// The viewer with every word the status line has for this document:
/// the cursor mode, indexing, follow and the mouse state.
fn every_word(size: Size) -> (EventLoop, Gate, tempfile::TempDir) {
    let (tmp, path) = project("big.json", &large_json());
    let (mut view, gate) = held(&path, size, Glyphs::Unicode, true);
    ok(&mut view, "user.follow", json!({"state": "start"}));
    ok(&mut view, "user.follow", json!({"state": "pause"}));
    key(&mut view, "v");
    view.session_mut().registry().bus().publish(
        "sym.progressed",
        json!({"job": "j99", "progress": {"files": 1, "symbols": 1}}),
    );
    // A turn of the loop, as the worker's progress wakes it.
    ok(&mut view, "view.info", json!({}));
    (view, gate, tmp)
}

#[test]
fn the_word_is_after_indexing_and_before_follow() {
    let (mut view, _gate, _tmp) = every_word(WIDE);
    let row = status(&mut view);
    assert!(
        row.contains("cursor  indexing…  formatting…  follow paused  no mouse  "),
        "{row:?}"
    );
}

/// The words go from the last: the mouse state, `follow`, this one,
/// `indexing…`, the mode's.
#[test]
fn in_a_narrowing_window_the_word_goes_after_follow_and_before_indexing() {
    let words = [
        "cursor",
        "indexing…",
        "formatting…",
        "follow paused",
        "no mouse",
    ];
    let mut counts = Vec::new();
    for width in 20..=100 {
        let (mut view, _gate, _tmp) = every_word(Size { width, height: 10 });
        let row = status(&mut view);
        let shown = words.iter().take_while(|word| row.contains(**word)).count();
        for word in &words[shown..] {
            assert!(!row.contains(word), "{width}: {row:?}");
        }
        assert!(row.contains("1/1 100%"), "{width}: {row:?}");
        counts.push(shown);
    }
    assert!(counts.is_sorted(), "{counts:?}");
    for shown in 0..=words.len() {
        assert!(counts.contains(&shown), "never {shown}: {counts:?}");
    }
}

/// How many characters of `text` from its start the row shows.
fn shown_of(row: &str, text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    (0..=chars.len())
        .rev()
        .find(|&n| row.contains(&chars[..n].iter().collect::<String>()))
        .unwrap_or(0)
}

/// The status line after the key `pressed`, with the rows awaited
/// (by `format.auto`) or not.
fn after_key(
    path: &std::path::Path,
    width: u16,
    glyphs: Glyphs,
    awaited: bool,
    pressed: &str,
) -> String {
    let size = Size { width, height: 10 };
    let (mut view, _gate) = held(path, size, glyphs, awaited);
    key(&mut view, pressed);
    status(&mut view)
}

/// At every width, what the key `pressed` puts on the status line
/// (`text`, a message or pending keys) is drawn as it is without the
/// word; at 80 columns the word is there beside it, whole.
fn never_cut_for_the_word(pressed: &str, text: &str) {
    let (_tmp, path) = project("big.json", &large_json());
    for (glyphs, word) in [(Glyphs::Unicode, WORD), (Glyphs::Ascii, "formatting...")] {
        let mut whole_at_80 = false;
        for width in [120, 80, 70, 60, 50, 45, 40, 34, 28, 24, 20] {
            let without = after_key(&path, width, glyphs, false, pressed);
            let with = after_key(&path, width, glyphs, true, pressed);
            assert_eq!(
                shown_of(&with, text),
                shown_of(&without, text),
                "{width}: {with:?} and {without:?}"
            );
            if width == 80 {
                assert!(with.contains(word), "{width}: {with:?}");
                whole_at_80 = with.contains(text);
            }
        }
        assert!(whole_at_80, "{text:?} at 80 columns");
    }
}

#[test]
fn a_message_is_never_cut_for_the_word() {
    never_cut_for_the_word("L", "  nothing to go forward to");
}

#[test]
fn a_longer_message_is_never_cut_for_the_word() {
    never_cut_for_the_word("n", "  no pattern has been searched for");
}

#[test]
fn the_pending_keys_are_never_cut_for_the_word() {
    never_cut_for_the_word("m", "  m");
}
