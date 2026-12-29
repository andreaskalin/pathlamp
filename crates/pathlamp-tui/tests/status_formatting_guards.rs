//! What never says `formatting…`: a file that is formatted at once.

mod formatting_word_common;

use formatting_word_common::*;
use pathlamp_layout::Glyphs;

/// Held, so a job would still be awaited on the screens looked at.
fn formatted_at_once(name: &str, text: &str) {
    let (_tmp, path) = project(name, text);
    let (mut view, gate) = held(&path, WIDE, Glyphs::Unicode, true);
    let row = status(&mut view);
    assert!(!row.contains("formatting"), "{row:?}");
    assert!(row.contains("formatted"), "{row:?}");
    for _ in 0..2 {
        key(&mut view, "=");
        let row = status(&mut view);
        assert!(!row.contains("formatting"), "{row:?}");
    }
    assert_eq!(gate.arrived(), 0, "no job was started");
}

#[test]
fn a_small_json_file_never_says_it() {
    let text = format!("[{}1]\n", "1,".repeat(400));
    formatted_at_once("small.json", &text);
}

#[test]
fn a_small_xml_file_never_says_it() {
    let text = format!("<a>{}</a>\n", "<b>x</b>".repeat(100));
    formatted_at_once("small.xml", &text);
}

/// JSON Lines of any size is formatted at once, by no job.
#[test]
fn a_large_json_lines_file_is_formatted_at_once_and_never_says_it() {
    let text = large_jsonl();
    assert!(text.len() > 256 * 1024);
    formatted_at_once("big.jsonl", &text);
}
