//! Search, a click, copying, the switch to the text as it is written and links
//! go by places in the file. They find and take the right text in a line with
//! more marks than open blocks (the rule is in
//! `crates/pathlamp-markdown/tests/nesting_limit.rs`), whose first blocks are
//! left out where there is no room for them.

// Both helpers have the one that keeps files unwatched.
#![allow(clippy::duplicate_mod)]

mod mouse_common;
mod mouse_select_common;
mod written_common;

use std::time::Duration;

use mouse_select_common::{click, copied, selected, selecting};
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};
use written_common::{Viewer, viewer_with};

/// Starts of lines with marks past a limit, and what of them is text.
fn starts() -> [(String, String); 4] {
    [
        (">".repeat(20), ">".repeat(4)),
        ("> - ".repeat(10), "> - > - ".to_string()),
        ("- ".repeat(18), "- - ".to_string()),
        ("> ".repeat(15) + "> 1. ", "1. ".to_string()),
    ]
}

/// The deep line has words that wrap in both windows; one stands before it.
fn document(start: &str) -> String {
    format!(
        "before it\n\n{start}x alpha beta gamma delta epsilon zeta omega theta [iota](other.md) kappa\n\nlast words\n"
    )
}

/// All 16 blocks are drawn at 48 columns, and 11 of them at 30.
const SIZES: [Size; 2] = [
    Size {
        width: 48,
        height: 30,
    },
    Size {
        width: 30,
        height: 30,
    },
];

/// Each start of [`starts`] in each window.
fn cases() -> impl Iterator<Item = (Size, String, String)> {
    let in_windows = |size: Size| starts().map(|(start, rest)| (size, start, rest));
    SIZES.into_iter().flat_map(in_windows)
}

fn viewer(size: Size, start: &str) -> Viewer {
    let files = [
        ("doc.md", document(start)),
        ("other.md", "# Other\n".to_string()),
    ];
    let files: Vec<_> = files
        .iter()
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    viewer_with(&files, size, &[])
}

const WORDS: [&str; 10] = [
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "omega", "theta", "iota", "kappa",
];

/// The place of `word` in `text`, as a word of its own.
fn place(text: &str, word: &str) -> usize {
    let is_letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let found = text.match_indices(word).find(|(at, _)| {
        !is_letter(text[..*at].chars().next_back())
            && !is_letter(text[at + word.len()..].chars().next())
    });
    found.expect("the word is in the text").0
}

#[test]
fn a_search_finds_and_marks_each_word_and_the_marks_that_are_text() {
    for (size, start, rest) in cases() {
        let mut v = viewer(size, &start);
        for word in WORDS {
            let params = json!({ "pattern": format!("\\b{word}\\b"), "mode": "regex" });
            v.ok("search.start", params);
            v.ok("search.accept", json!({}));
            let cursor = v.ok("view.cursor", json!({}));
            assert_eq!(cursor["line"], 3, "{word} in {start:?}: {cursor}");
            let marked = v.marked(word);
            assert!(
                marked.iter().all(|mark| *mark),
                "{word} in {start:?}: {:#?}",
                v.body()
            );
        }
        // The marks that are text, and what is behind them.
        let pattern = format!("{rest}x");
        v.ok(
            "search.start",
            json!({ "pattern": pattern, "mode": "plain" }),
        );
        v.ok("search.accept", json!({}));
        assert_eq!(v.ok("view.cursor", json!({}))["line"], 3, "{pattern:?}");
        // On one row where there is room for it.
        if size.width == 48 {
            let marked = v.marked(&pattern);
            assert!(
                marked.iter().all(|mark| *mark),
                "{pattern:?}: {:#?}",
                v.body()
            );
        }
    }
}

fn double_click(view: &mut EventLoop, at: (u16, u16)) {
    view.front_end_mut().advance_clock(MULTI_CLICK_INTERVAL * 2);
    click(view, at.0, at.1);
    view.front_end_mut().advance_clock(Duration::from_millis(1));
    click(view, at.0, at.1);
}

/// The 1-based cell of `word` as a word of its own.
fn cell(view: &mut EventLoop, word: &str) -> (u16, u16) {
    let rows = mouse_common::screen(view);
    let is_letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    for (y, row) in rows.iter().enumerate() {
        for (at, _) in row.match_indices(word) {
            let after = row[at + word.len()..].chars().next();
            if !is_letter(row[..at].chars().next_back()) && !is_letter(after) {
                let x = row[..at].chars().count() + 1;
                return (u16::try_from(x).unwrap(), u16::try_from(y + 1).unwrap());
            }
        }
    }
    panic!("{word:?} is not whole on a row: {rows:#?}");
}

#[test]
fn a_double_click_takes_the_word_that_is_under_it() {
    for (size, start, _) in cases() {
        let (mut view, _dir) = selecting(&document(&start), "doc.md", size.width, size.height);
        // Not the link, which a click follows.
        for word in WORDS.into_iter().filter(|word| *word != "iota") {
            let at = cell(&mut view, word);
            double_click(&mut view, at);
            assert_eq!(selected(&mut view).as_deref(), Some(word), "in {start:?}");
        }
    }
}

/// What is copied is what the file has, the marks that are text included.
#[test]
fn a_selection_copies_what_is_written() {
    for (size, start, rest) in cases() {
        let text = document(&start);
        let (mut view, _dir) = selecting(&text, "doc.md", size.width, size.height);
        // From the first of the marks that are text to the end of a word on a
        // later row.
        let rows = mouse_common::screen(&mut view);
        let first = rest.trim_end();
        let has_it = |row: &String| row.contains(first);
        let row = rows
            .iter()
            .position(has_it)
            .unwrap_or_else(|| panic!("no {first:?}: {rows:#?}"));
        let before = &rows[row][..rows[row].find(first).unwrap()];
        let col = u16::try_from(before.chars().count() + 1).unwrap();
        let from = (col, u16::try_from(row + 1).unwrap());
        let to = cell(&mut view, "epsilon");
        assert!(to.1 > from.1, "the text is on several rows: {rows:#?}");
        let to = (to.0 + 6, to.1);
        mouse_select_common::motion(&mut view, from, to);
        mouse_select_common::release(&mut view, from, to);
        mouse_common::ok(&mut view, "sel.yank", json!({ "target": "selection" }));
        let end = place(&text, "epsilon") + "epsilon".len();
        let expected = &text[place(&text, "x") - rest.len()..end];
        assert_eq!(
            copied().last().map(String::as_str),
            Some(expected),
            "{start:?}"
        );
    }
}

/// The switch keeps the line, and the source has every mark; back again the
/// document is as before.
#[test]
fn the_text_as_it_is_written_has_every_mark() {
    for (size, start, _) in cases() {
        let text = document(&start);
        let mut v = viewer(size, &start);
        v.go_to(3);
        let rendered = v.body();
        v.press(&["="]);
        assert_eq!(v.format()["enabled"], Value::Bool(false));
        assert_eq!(v.line(), 3);
        // The deep line is wrapped at the width.
        let body = v.body();
        let line = text.lines().nth(2).unwrap();
        let rows = line.len().div_ceil(usize::from(size.width));
        let shown = body[2..2 + rows].concat();
        // A row on the screen has no blanks at its end.
        let solid = |text: &str| -> String { text.split_whitespace().collect() };
        assert_eq!(solid(&shown), solid(line));
        v.press(&["="]);
        assert_eq!(v.format()["enabled"], Value::Bool(true));
        assert_eq!(v.line(), 3);
        assert_eq!(v.body(), rendered);
    }
}

/// A search on the text as it is written marks the same words.
#[test]
fn a_search_in_the_text_as_it_is_written_finds_the_words() {
    for (size, start, _) in cases() {
        let mut v = viewer(size, &start);
        v.press(&["="]);
        for word in ["kappa", "alpha"] {
            v.ok("search.start", json!({ "pattern": word }));
            v.ok("search.accept", json!({}));
            assert_eq!(v.line(), 3);
        }
    }
}

#[test]
fn a_link_in_the_deep_line_is_followed() {
    for (size, start, _) in cases() {
        let (mut view, _dir) = selecting(&document(&start), "doc.md", size.width, size.height);
        let links = mouse_common::ok(&mut view, "doc.links", json!({}));
        let found: Vec<&Value> = links["links"].as_array().unwrap().iter().collect();
        let own: Vec<_> = found
            .iter()
            .filter(|link| link["target"] == "other.md")
            .collect();
        assert_eq!(own.len(), 1, "{links}");
        let at = place(&document(&start), "iota") - 1;
        assert_eq!(own[0]["source"]["start"]["offset"], json!(at), "{links}");
        let (x, y) = cell(&mut view, "iota");
        click(&mut view, x, y);
        assert_eq!(mouse_common::current(&mut view), "other.md", "{start:?}");
    }
}
