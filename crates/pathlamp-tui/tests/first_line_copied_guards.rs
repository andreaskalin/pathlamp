//! What stays as it was when the first line of a file is copied without its
//! byte order mark (`first_line_copied.rs`): a U+FEFF elsewhere is copied,
//! and places and `doc.text` count the mark.

mod first_line_copied_common;
mod mouse_common;
mod mouse_select_common;

use first_line_copied_common::*;
use mouse_select_common::*;
use serde_json::{Value, json};

#[test]
fn guard_a_mark_that_is_not_the_files_first_character_is_copied() {
    // Within a line, at the start of a line, and after the file's own mark.
    for (text, range, expected) in [
        ("a\u{feff}b\n", 0..5, "a\u{feff}b"),
        ("a\n\u{feff}b\n", 2..6, "\u{feff}b"),
        ("\u{feff}\u{feff}a\n", 3..7, "\u{feff}a"),
    ] {
        for written in [false, true] {
            let (mut view, _tmp) = opened("a.md", written, text);
            set(&mut view, range.start, range.end);
            assert_eq!(taken(&mut view), expected, "{text:?}, {written}");
        }
    }
    let (mut view, _tmp) = opened("a.txt", false, "a\n\u{feff}b\n");
    ok(&mut view, "view.cursor", json!({"line": 2}));
    ok(&mut view, "sel.yank", json!({"target": "line"}));
    assert_eq!(copied(), ["\u{feff}b"]);
}

#[test]
fn guard_places_and_the_text_of_the_file_are_as_they_are() {
    let text = "\u{feff}one\ntwo\n";
    let (mut view, _tmp) = opened("a.txt", false, text);
    ok(&mut view, "sel.start", json!({"mode": "line"}));
    let range = ok(&mut view, "sel.get", json!({}))["range"].clone();
    let place =
        |line: usize, offset: usize| -> Value { json!({"line": line, "col": 1, "offset": offset}) };
    assert_eq!(range, json!({"start": place(1, 0), "end": place(2, 7)}));
    assert_eq!(doc_text(&mut view, 0, 7), "\u{feff}one\n");
    let path = ok(&mut view, "session.info", json!({}))["location"]["path"].clone();
    let path = path.as_str().unwrap();
    ok(&mut view, "sel.yank", json!({"target": "location"}));
    assert_eq!(copied(), [format!("{path}:1")]);
}

#[test]
fn guard_by_characters_from_the_first_character_shown_the_mark_is_not_selected() {
    for (name, written, text, end) in [
        ("a.md", false, "# one\n", "one"),
        ("a.md", true, "# one\n", "# one"),
        ("a.rs", false, "fn a() {}\n", "fn a() {}"),
    ] {
        let (mut view, _tmp) = opened(name, written, &format!("{MARK}{text}"));
        ok(&mut view, "sel.start", json!({"mode": "char"}));
        key(&mut view, "$");
        assert_eq!(taken(&mut view), end, "{name}, as written: {written}");
    }
}
