//! `reading…` has the place of `formatting…` on the status line, and like it
//! never takes a column from a message or from the pending keys (P128;
//! release 5, large-file-parsed-beside-the-loop).

mod large_file_common;

use std::path::Path;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;
use tempfile::TempDir;

/// The viewer with every word the status line has for this document: the
/// cursor mode, indexing, follow and the mouse state.
fn every_word(size: Size) -> (EventLoop, Held, TempDir) {
    let (tmp, path) = project("big.csv", &csv());
    let (mut view, held) = held(&path, size, Glyphs::Unicode);
    ok(&mut view, "user.follow", json!({"state": "start"}));
    ok(&mut view, "user.follow", json!({"state": "pause"}));
    key(&mut view, "v");
    view.session_mut().registry().bus().publish(
        "sym.progressed",
        json!({"job": "j99", "progress": {"files": 1, "symbols": 1}}),
    );
    // A turn of the loop, as the worker's progress wakes it.
    ok(&mut view, "view.info", json!({}));
    (view, held, tmp)
}

#[test]
fn the_word_is_after_indexing_and_before_follow() {
    let (mut view, _held, _tmp) = every_word(WIDE);
    let row = status(&mut view);
    assert!(
        row.contains("cursor  indexing…  reading…  follow paused  no mouse  "),
        "{row:?}"
    );
}

/// The words go from the last: the mouse state, `follow`, this one,
/// `indexing…`, the mode's.
#[test]
fn in_a_narrowing_window_the_word_goes_after_follow_and_before_indexing() {
    let words = ["cursor", "indexing…", WORD, "follow paused", "no mouse"];
    let mut counts = Vec::new();
    for width in (20..=100).step_by(2) {
        let (mut view, _held, _tmp) = every_word(Size { width, height: 10 });
        let row = status(&mut view);
        let shown = words.iter().take_while(|word| row.contains(**word)).count();
        for word in &words[shown..] {
            assert!(!row.contains(word), "{width}: {row:?}");
        }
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

/// The status line after the key `pressed`, while the file is read or not.
fn after_key(path: &Path, width: u16, glyphs: Glyphs, reading: bool, pressed: &str) -> String {
    let size = Size { width, height: 10 };
    let mut view = if reading {
        held(path, size, glyphs).0
    } else {
        at_once(path, size, glyphs)
    };
    key(&mut view, pressed);
    status(&mut view)
}

/// At every width, what the key `pressed` puts on the status line (`text`, a
/// message or pending keys) is drawn as it is without the word; at 80
/// columns the word is there beside it, whole.
fn never_cut_for_the_word(pressed: &str, text: &str) {
    let (_tmp, path) = project("big.csv", &csv());
    for (glyphs, word) in [(Glyphs::Unicode, WORD), (Glyphs::Ascii, "reading...")] {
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
