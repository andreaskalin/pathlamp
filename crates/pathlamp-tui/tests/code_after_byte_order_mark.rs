//! A code block behind a byte order mark is, in both views of the file, what
//! it is without the mark, and its lines are copied as they are written.

mod source_colours_common;

use pathlamp_theme::Style;
use serde_json::json;
use source_colours_common::{TALL, viewer};

const MARK: &str = "\u{feff}";

/// A block each, whose second line of code is `  b`.
const BLOCKS: [&str; 4] = [
    "```\na\n  b\n```\n",
    "    a\n      b\n",
    "```math\na\n  b\n```\n",
    "- ```\n  a\n    b\n  ```\n",
];

/// Each character of `text` on the screen: its place, its cell and its look.
fn shown(text: &str, written: bool) -> Vec<(usize, String, (u16, u16), Style)> {
    let mut v = viewer(text, TALL);
    if written {
        v.write_out();
    }
    v.settle();
    let cells = v.cells().into_iter();
    cells.map(|c| (c.at, c.text, c.cell, c.style)).collect()
}

/// `md` is shown alike behind a mark, each character that much further on in
/// the file.
#[track_caller]
fn assert_shown_alike(md: &str, written: bool) {
    let mut expected = shown(md, written);
    for (at, ..) in &mut expected {
        *at += MARK.len();
    }
    assert_eq!(shown(&format!("{MARK}{md}"), written), expected, "{md:?}");
}

/// What is copied (`sel.yank` copies what `sel.get` tells) of the line of
/// `text` that `b` is on, selected by characters from the first of its row
/// to the last.
fn copied(text: &str, written: bool) -> String {
    let mut v = viewer(text, TALL);
    if written {
        v.write_out();
    }
    let line = text[..text.find('b').unwrap()].matches('\n').count() + 1;
    v.go_to(line);
    v.ok("sel.start", json!({"mode": "char"}));
    v.press(&["$"]);
    let selected = v.ok("sel.get", json!({}));
    selected["text"].as_str().unwrap().to_owned()
}

#[test]
fn rendered_the_code_is_the_same_behind_a_mark() {
    for md in BLOCKS {
        assert_shown_alike(md, false);
    }
}

#[test]
fn as_written_the_code_is_the_same_behind_a_mark() {
    for md in BLOCKS {
        assert_shown_alike(md, true);
    }
}

#[test]
fn a_line_of_the_code_is_copied_with_its_indent() {
    for md in BLOCKS {
        assert_eq!(copied(md, false), "  b", "no mark: {md:?}");
        assert_eq!(copied(&format!("{MARK}{md}"), false), "  b", "{md:?}");
    }
}

#[test]
fn guard_as_written_a_line_is_copied_whole() {
    for md in BLOCKS {
        let line = md.lines().find(|line| line.contains('b')).unwrap();
        assert_eq!(copied(&format!("{MARK}{md}"), true), line, "{md:?}");
    }
}

#[test]
fn guard_code_in_a_quote_is_the_same_behind_a_mark() {
    let md = "> ```\n> a\n>   b\n> ```\n";
    assert_shown_alike(md, false);
    assert_shown_alike(md, true);
    assert_eq!(copied(&format!("{MARK}{md}"), false), "  b");
}
