//! A reload of unchanged text keeps the place in hard-wrapped markdown and
//! in formatted JSON Lines (release 2, reload-place-markdown): through the
//! dispatcher, on a viewer that watches nothing, with `doc.reload` called
//! explicitly.
//!
//! The viewer is 40 columns by 12 rows in the sweeps, 60 by 16 in the
//! named cases.

mod mouse_common;

use std::path::Path;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

const SWEEP: Size = Size {
    width: 40,
    height: 12,
};
const NAMED: Size = Size {
    width: 60,
    height: 16,
};

fn reload(view: &mut EventLoop, path: &Path) {
    ok(view, "doc.reload", json!({"path": path.to_str().unwrap()}));
}

fn body(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

/// Everything a reload must leave alone: the cursor and top (`view.info`),
/// the cursor's row index, column and offset (`view.cursor`), the place
/// the session reports (`session.info` `location.pos`) and the screen.
#[derive(Debug, PartialEq)]
struct Place {
    cursor: u64,
    top: u64,
    index: Value,
    col: Value,
    offset: Value,
    pos: Value,
    screen: Vec<String>,
}

fn place(view: &mut EventLoop) -> Place {
    let info = info(view);
    let at = ok(view, "view.cursor", json!({}));
    let session = ok(view, "session.info", json!({}));
    Place {
        cursor: info["cursor"].as_u64().unwrap(),
        top: info["top"].as_u64().unwrap(),
        index: at["index"].clone(),
        col: at["col"].clone(),
        offset: at["offset"].clone(),
        pos: session["location"]["pos"].clone(),
        screen: body(view),
    }
}

/// What differs between two places, in words.
fn difference(before: &Place, after: &Place) -> String {
    let mut parts = vec![];
    for (name, a, b) in [
        ("cursor", json!(before.cursor), json!(after.cursor)),
        ("top", json!(before.top), json!(after.top)),
        ("index", before.index.clone(), after.index.clone()),
        ("col", before.col.clone(), after.col.clone()),
        ("offset", before.offset.clone(), after.offset.clone()),
        ("pos", before.pos.clone(), after.pos.clone()),
    ] {
        if a != b {
            parts.push(format!("{name} {a} -> {b}"));
        }
    }
    if before.screen != after.screen {
        parts.push("screen".to_owned());
    }
    parts.join(", ")
}

/// Reloads the unchanged file at the place the view is on; `Some(words)`
/// when something moved.
fn moved_by_reload(view: &mut EventLoop, path: &Path) -> Option<String> {
    let before = place(view);
    reload(view, path);
    let after = place(view);
    (before != after).then(|| difference(&before, &after))
}

/// Reloads at many places: the top scrolled down a row at a time, and at
/// each the cursor moved down by each of a few steps (independently of the
/// top), with the column cursor off and on. Fails with the places that
/// moved, the first ten.
fn sweep(name: &str, path: &Path) {
    let mut moved = vec![];
    let mut tried = 0;
    for column in [false, true] {
        let mut view = viewing_path(path, SWEEP, false);
        if column {
            ok(&mut view, "view.column", json!({"enabled": true}));
        }
        for scrolled in (0..75).step_by(3) {
            for presses in [0usize, 1, 2, 4, 6] {
                // Each place is made again from the top of the document,
                // so that a reload that moves something does not disturb
                // the next place.
                ok(
                    &mut view,
                    "view.goto",
                    json!({"target": "line", "value": 1}),
                );
                if scrolled > 0 {
                    ok(
                        &mut view,
                        "view.scroll",
                        json!({"unit": "line", "count": scrolled}),
                    );
                }
                for _ in 0..presses {
                    key(&mut view, "j");
                }
                tried += 1;
                if let Some(what) = moved_by_reload(&mut view, path) {
                    moved.push(format!(
                        "column {column}, scrolled {scrolled}, {presses} presses: {what}"
                    ));
                }
            }
        }
    }
    assert!(
        moved.is_empty(),
        "{name}: {} of {tried} reloads moved the place; the first ten: {:#?}",
        moved.len(),
        &moved[..moved.len().min(10)]
    );
}

fn fixture(sub: &str, name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(sub)
            .join(name),
    )
    .unwrap();
    file(name, &text)
}

/// Paragraphs of hard-wrapped lines of different lengths, so that source
/// lines start in the middle of rows.
fn joined(paragraphs: usize) -> String {
    (1..=paragraphs)
        .map(|p| {
            (1..=6)
                .map(|l| format!("p{p}l{l} {}\n", "word ".repeat(4 + (l * 7 + p) % 23)))
                .collect::<String>()
                + "\n"
        })
        .collect()
}

/// A mixture of the blocks: a heading, a joined paragraph, a list with
/// continuation lines, a table and a code block.
fn mixed() -> String {
    let para = |tag: &str| {
        (1..=4)
            .map(|l| format!("{tag}l{l} {}\n", "text ".repeat(5 + l * 3)))
            .collect::<String>()
    };
    format!(
        "# Heading one\n\n{}\n- item one {}\n  continued {}\n- item two\n\n\
         | a | b |\n|---|---|\n| 1 | {} |\n| 2 | two |\n\n```\ncode line one\n\ncode after blank\n```\n\n\
         ## Heading two\n\n{}\n> quoted {}\n> more {}\n",
        para("a"),
        "x ".repeat(18),
        "y ".repeat(22),
        "cell ".repeat(9),
        para("b"),
        "q ".repeat(20),
        "r ".repeat(25),
    )
}

#[test]
fn a_reload_of_unchanged_joined_paragraphs_moves_nothing() {
    let (_dir, path) = file("joined.md", &joined(8));
    sweep("joined.md", &path);
}

#[test]
fn a_reload_of_an_unchanged_mix_of_blocks_moves_nothing() {
    let (_dir, path) = file("mixed.md", &mixed());
    sweep("mixed.md", &path);
}

#[test]
fn a_reload_of_unchanged_blocks_fixture_moves_nothing() {
    let (_dir, path) = fixture("markdown", "blocks.md");
    sweep("blocks.md", &path);
}

#[test]
fn a_reload_of_unchanged_nested_lists_fixture_moves_nothing() {
    let (_dir, path) = fixture("markdown", "nested-lists.md");
    sweep("nested-lists.md", &path);
}

#[test]
fn a_reload_of_unchanged_outline_fixture_moves_nothing() {
    let (_dir, path) = fixture("markdown", "outline.md");
    sweep("outline.md", &path);
}

#[test]
fn a_reload_of_unchanged_gfm_fixture_moves_nothing() {
    let (_dir, path) = fixture("markdown", "gfm.md");
    sweep("gfm.md", &path);
}

#[test]
fn a_reload_of_unchanged_formatted_json_lines_moves_nothing() {
    let (_dir, path) = fixture("data", "events.jsonl");
    let mut view = viewing_path(&path, SWEEP, false);
    assert_eq!(info(&mut view)["format"]["formatted"], json!(true));
    sweep("events.jsonl", &path);
}

#[test]
fn a_reload_of_unchanged_mid_log_json_lines_moves_nothing() {
    let (_dir, path) = fixture("data", "mid-log.jsonl");
    sweep("mid-log.jsonl", &path);
}

/// Two paragraph lines where the second starts in the middle of a row.
fn mid_row_start() -> String {
    format!(
        "first {}\nsecond {}\nthird {}\n\nlast\n",
        "aa ".repeat(10),
        "bb ".repeat(40),
        "cc ".repeat(30)
    )
}

#[test]
fn the_cursor_on_a_later_row_of_a_line_that_starts_mid_row_stays_there() {
    let (_dir, path) = file("a.md", &mid_row_start());
    let mut view = viewing_path(&path, NAMED, false);
    // Premise: a row whose source line is 2 and that does not hold the
    // start of line 2 (a later row of it).
    let mut found = false;
    for _ in 0..8 {
        key(&mut view, "j");
        let at = ok(&mut view, "view.cursor", json!({}));
        let row = (at["index"].as_u64().unwrap() - top(&mut view) + 1) as usize;
        if cursor(&mut view) == 2 && !screen(&mut view)[row].contains("second") {
            found = true;
            break;
        }
    }
    assert!(found, "no later row of line 2: {:#?}", screen(&mut view));
    let before = place(&mut view);
    reload(&mut view, &path);
    let after = place(&mut view);
    assert_eq!(difference(&before, &after), "");
}

/// The row index and screen row (in `screen`) of the cursor.
fn cursor_row(view: &mut EventLoop) -> (u64, usize) {
    let index = ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    (index, (index - top(view) + 1) as usize)
}

/// Scrolls a row at a time, with the column cursor on, until the cursor is
/// on an empty row for which `between` holds of the rows above and below
/// it (their text).
fn on_empty_row_between(
    view: &mut EventLoop,
    between: impl Fn(&str, &str) -> bool,
) -> Option<Vec<String>> {
    for _ in 0..40 {
        let (_, row) = cursor_row(view);
        let rows = screen(view);
        if rows[row].trim().is_empty() && between(&rows[row - 1], rows[row + 1].as_str()) {
            return Some(rows);
        }
        ok(view, "view.scroll", json!({"unit": "line", "count": 1}));
    }
    None
}

#[test]
fn the_column_cursor_on_an_empty_markdown_row_stays_there() {
    let text = "# Title\n\nIntro paragraph.\n\n## Hello World\n\n### What is new\n\n\
                ## Last\n\nclosing words\n";
    let (_dir, path) = file("a.md", text);
    let mut view = viewing_path(&path, SWEEP, false);
    ok(&mut view, "view.column", json!({"enabled": true}));
    // Premise: the cursor is on an empty row just above a heading.
    let rows = on_empty_row_between(&mut view, |_, below| below.starts_with("##"));
    assert!(rows.is_some(), "no empty row above a heading");
    let before = place(&mut view);
    reload(&mut view, &path);
    let after = place(&mut view);
    assert_eq!(difference(&before, &after), "");
}

#[test]
fn the_column_cursor_on_the_blank_row_between_json_lines_records_stays_there() {
    let (_dir, path) = fixture("data", "events.jsonl");
    let mut view = viewing_path(&path, SWEEP, false);
    assert_eq!(info(&mut view)["format"]["formatted"], json!(true));
    ok(&mut view, "view.column", json!({"enabled": true}));
    // Premise: the cursor is on the empty row between two records.
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 20}),
    );
    let rows = on_empty_row_between(&mut view, |above, below| {
        above.trim() == "}" && below.trim() == "{"
    });
    assert!(rows.is_some(), "no blank row between records");
    let before = place(&mut view);
    reload(&mut view, &path);
    let after = place(&mut view);
    assert_eq!(difference(&before, &after), "");
}

#[test]
fn lines_inserted_above_a_joined_paragraph_leave_the_cursor_on_its_text_and_row() {
    let text = joined(4);
    let inserted = format!("new-1 {}\nnew-2 short\n\n{text}", "word ".repeat(30));
    let mut failures = vec![];
    // The cursor on each of the rows of the second paragraph in turn,
    // among them rows that continue a line that starts mid-row.
    for presses in 0..10 {
        let (_dir, path) = file("a.md", &text);
        let mut view = viewing_path(&path, NAMED, false);
        ok(
            &mut view,
            "view.goto",
            json!({"target": "line", "value": 8}),
        );
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": -3}),
        );
        for _ in 0..presses {
            key(&mut view, "j");
        }
        let (_, row_before) = cursor_row(&mut view);
        let text_before = screen(&mut view)[row_before].clone();
        let cursor_before = cursor(&mut view);
        std::fs::write(&path, &inserted).unwrap();
        reload(&mut view, &path);
        let (_, row_after) = cursor_row(&mut view);
        let after = (
            cursor(&mut view),
            row_after,
            screen(&mut view)[row_after].clone(),
        );
        if after != (cursor_before + 3, row_before, text_before.clone()) {
            failures.push(format!(
                "{presses} presses: cursor {cursor_before} on row {row_before} {text_before:?}, then {after:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
