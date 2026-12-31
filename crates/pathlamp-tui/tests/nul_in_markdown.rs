//! A NUL in markdown is a character of the text: it is seen as `^@`, as in a
//! plain text file, and what is selected, copied or sent is what the same
//! bytes give in a text file. No raw NUL is on the screen or in what leaves
//! the viewer as text.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

fn viewer(name: &str, text: &str) -> (EventLoop, TempDir) {
    selecting(text, name, 80, 24)
}

/// The rows of the document that are not blank: without the breadcrumbs
/// above and the two status rows below.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let lines = screen(view);
    lines[1..lines.len() - 2]
        .iter()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

fn shown(name: &str, text: &str) -> Vec<String> {
    let (mut view, _dir) = viewer(name, text);
    rows(&mut view)
}

#[test]
fn a_line_that_only_a_nul_keeps_from_being_markup_is_shown_as_in_a_text_file() {
    let lines = [
        ("#\0a", "#^@a"),
        ("-\0a", "-^@a"),
        ("1.\0a", "1.^@a"),
        ("\0\0\0\0a", "^@^@^@^@a"),
        ("---\0", "---^@"),
    ];
    for (text, expected) in lines {
        let plain = shown("t.txt", text);
        assert!(plain[0].ends_with(expected), "{text:?}: {plain:?}");
        assert_eq!(shown("t.md", text), [expected], "{text:?}");
    }
}

#[test]
fn a_nul_is_shown_wherever_it_is_in_the_text_of_markdown() {
    let cases: [(&str, &[&str]); 5] = [
        ("a\n\0\nb\n", &["a ^@ b"]),
        ("a\0\0\nb\n", &["a^@^@ b"]),
        ("x `a\0b` y\n", &["x a^@b y"]),
        ("`a\n\0b`\n", &["a ^@b"]),
        ("[a\0b](u)\n", &["a^@b"]),
    ];
    for (text, expected) in cases {
        assert_eq!(shown("t.md", text), expected, "{text:?}");
    }
}

#[test]
fn a_nul_is_shown_in_a_heading_a_quote_a_table_and_a_fence() {
    for (text, expected) in [
        ("# a\0b\n", "a^@b"),
        (">\0a\n", "^@a"),
        ("> a\n>\0b\n", "a ^@b"),
        ("| h |\n|---|\n| a\0b |\n", "a^@b"),
        ("```\na\0b\n```\n", "a^@b"),
    ] {
        let rows = shown("t.md", text);
        assert!(
            rows.iter().any(|row| row.contains(expected)),
            "{text:?}: {rows:?}"
        );
    }
}

/// A document with a NUL in every kind of place.
const EVERYWHERE: &str = "---\nk: \0\n---\n\n# Head\0ing\n\nte\0xt [li\0nk](no\0where \"ti\0tle\") \
     ![al\0t](p\0.png)[^1] <http://a\0b>\n\n```ru\0st\nco\0de\n```\n\n| a\0 | b |\n|---|---|\n\
     | \0 | c |\n\n[^1]: no\0te\n";

fn assert_no_nul(view: &mut EventLoop) {
    let lines = screen(view);
    assert!(!lines.iter().any(|line| line.contains('\0')), "{lines:#?}");
}

#[test]
fn no_raw_nul_is_on_the_screen_with_the_outline_and_a_followed_link() {
    let (mut view, _dir) = viewer("t.md", EVERYWHERE);
    assert_no_nul(&mut view);
    ok(&mut view, "pane.toggle", json!({ "name": "toc" }));
    let lines = screen(&mut view);
    let named = lines
        .iter()
        .map(|line| line.matches("Head^@ing").count())
        .sum::<usize>();
    assert_eq!(named, 2, "in the outline and in the text: {lines:#?}");
    assert_no_nul(&mut view);
    ok(&mut view, "pane.toggle", json!({ "name": "toc" }));
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "link", "direction": "next" }),
    );
    assert_no_nul(&mut view);
    key(&mut view, "enter");
    assert_no_nul(&mut view);
}

#[test]
fn a_link_to_an_address_with_a_nul_is_not_copied() {
    let (mut view, _dir) = viewer("t.md", "[a](http://no\0where)\n");
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "link", "direction": "next" }),
    );
    let refused = dispatch(&mut view, "sel.yank", json!({ "target": "link" })).unwrap_err();
    assert_eq!(refused["data"]["code"], "sel.unsafe_text", "{refused}");
    assert_eq!(copied(), [""; 0]);
}

/// The offsets of the characters that the column cursor stands on, from the
/// start to the end of a document of one row.
fn stops(view: &mut EventLoop) -> Vec<u64> {
    ok(view, "view.column", json!({ "enabled": true }));
    let mut stops = Vec::new();
    loop {
        let at = ok(view, "view.cursor", json!({}))["offset"]
            .as_u64()
            .expect("an offset");
        if stops.last() == Some(&at) {
            return stops;
        }
        stops.push(at);
        let next = json!({ "target": "char", "direction": "next" });
        let _ = dispatch(view, "view.goto", next);
    }
}

#[test]
fn a_nul_is_one_byte_for_the_cursor() {
    for (text, expected) in [
        ("#\0a", vec![0, 1, 2]),
        ("\0\0a", vec![0, 1, 2]),
        ("-\0é\0b", vec![0, 1, 2, 4, 5]),
    ] {
        let (mut view, _dir) = viewer("t.md", text);
        assert_eq!(stops(&mut view), expected, "{text:?}");
    }
}

/// What `sel.get` has of the bytes `start..end`, and what `sel.yank` copies
/// of them.
fn taken(name: &str, text: &str, start: usize, end: usize) -> (String, (usize, usize), String) {
    let (mut view, _dir) = viewer(name, text);
    set(&mut view, start, end);
    let got = selected(&mut view).expect("a selection");
    let range = sel_range(&mut view).expect("a selection");
    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    let copied = copied().pop().expect("a copy");
    (got, range, copied)
}

#[test]
fn what_is_selected_and_copied_is_that_of_a_text_file() {
    for (text, start, end, expected) in [
        ("#\0a", 0, 3, "#^@a"),
        ("#\0a", 1, 2, "^@"),
        ("-\0a", 0, 3, "-^@a"),
        ("1.\0a", 0, 4, "1.^@a"),
        ("\0\0\0\0a", 0, 5, "^@^@^@^@a"),
        ("a\n\0\nb", 0, 5, "a\n^@\nb"),
    ] {
        let expected = (expected.to_owned(), (start, end), expected.to_owned());
        assert_eq!(taken("t.txt", text, start, end), expected, "{text:?}");
        assert_eq!(taken("t.md", text, start, end), expected, "{text:?}");
    }
}

/// By the keys: the selection starts and ends where the screen says, so the
/// NUL must be shown there.
#[test]
fn a_nul_selected_with_the_keys_is_copied_as_from_a_text_file() {
    for name in ["t.txt", "t.md"] {
        let (mut view, _dir) = viewer(name, "#\0a");
        ok(&mut view, "view.column", json!({ "enabled": true }));
        ok(
            &mut view,
            "view.goto",
            json!({ "target": "char", "direction": "next" }),
        );
        key(&mut view, "v");
        key(&mut view, "y");
        assert_eq!(copied(), ["^@"], "{name}");
    }
}
