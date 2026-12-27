//! Shared by the tests of a search that leads into a drawn diagram (markdown
//! 6, mermaid-source): a document with two of them, and readers for which
//! blocks are shown as their source, what is marked and where the search is.
//!
//! A block is *opened* when a search has it show its source in its frame. A
//! test program that uses this has `draw_common` at its root.
#![allow(dead_code)]

use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

use crate::draw_common::*;

/// `paragraph <n>` for each of the numbers, an empty line after each.
pub fn paragraphs(numbers: std::ops::Range<usize>) -> String {
    numbers.map(|n| format!("paragraph {n}\n\n")).collect()
}

/// Two diagrams, whose nodes are named nowhere else, more than a screen of
/// 24 rows after them and one before:
///
/// ```text
/// 1-23 paragraphs 0-11     25-28 AB, its nodes on 27
/// 30-36 paragraphs 12-15   38-41 CD, its nodes on 40
/// 43-89 paragraphs 16-39
/// ```
pub fn two() -> String {
    format!(
        "{}{}\n{}{}\n{}",
        paragraphs(0..12),
        fenced(AB),
        paragraphs(12..16),
        fenced(CD),
        paragraphs(16..40)
    )
}

/// A viewer of `text` that has drawn what it draws, `width` by `height`.
pub fn sized(text: &str, width: u16, height: u16) -> Viewer {
    let setup = Setup {
        size: Size { width, height },
        ..Setup::default()
    };
    let mut v = viewer(text, setup);
    settle(&mut v.view);
    v
}

/// [`sized`] of a viewer that never draws: what a search in it shows is what
/// one in a block shown as its source is to show.
pub fn plain(text: &str, width: u16, height: u16) -> Viewer {
    let setup = Setup {
        size: Size { width, height },
        draw: false,
        ..Setup::default()
    };
    viewer(text, setup)
}

/// [`sized`] with a mouse.
pub fn with_mouse(text: &str, width: u16, height: u16) -> Viewer {
    let setup = Setup {
        size: Size { width, height },
        caps: caps(true),
        ..Setup::default()
    };
    let mut v = viewer(text, setup);
    settle(&mut v.view);
    v
}

/// `search.start`, with `pattern` a regular expression.
pub fn find(view: &mut EventLoop, pattern: &str) -> Value {
    let params = json!({"pattern": pattern, "mode": "regex"});
    ok(view, "search.start", params)
}

/// A search that is over: `n` goes on from its match.
pub fn found(view: &mut EventLoop, pattern: &str) {
    find(view, pattern);
    ok(view, "search.accept", json!({}));
}

pub fn run(view: &mut EventLoop, method: &str) -> Value {
    ok(view, method, json!({}))
}

/// `text` typed, a key to a character.
pub fn typed(view: &mut EventLoop, text: &str) {
    for c in text.chars() {
        let name = if c == ' ' {
            "space".into()
        } else {
            c.to_string()
        };
        key(view, &name);
    }
}

pub fn cursor_mode(view: &mut EventLoop, on: bool) {
    ok(view, "view.column", json!({"enabled": on}));
}

/// The cursor on source line `line`, `row` rows from the top of the screen,
/// which is at least the margin of 2 from its edges.
pub fn put(v: &mut Viewer, line: u64, row: u64) {
    let index = ok(&mut v.view, "view.cursor", json!({"line": line}))["index"].clone();
    let wanted = index.as_i64().unwrap() - i64::try_from(row).unwrap();
    let away = wanted - i64::try_from(top(&mut v.view)).unwrap();
    let scroll = json!({"unit": "line", "count": away});
    ok(&mut v.view, "view.scroll", scroll);
    ok(&mut v.view, "view.cursor", json!({"line": line}));
    assert_eq!(cursor(&mut v.view), line, "the premise");
    assert_eq!(screen_row(&mut v.view), row, "the premise");
}

/// The row of the screen the cursor is on, from 0 under the breadcrumbs.
pub fn screen_row(view: &mut EventLoop) -> u64 {
    let at = ok(view, "view.cursor", json!({}));
    at["index"].as_u64().unwrap() - top(view)
}

/// The source line and the offset the session is at.
pub fn location(view: &mut EventLoop) -> (u64, u64) {
    let pos = run(view, "session.info")["location"]["pos"].clone();
    let number = |name: &str| pos[name].as_u64().unwrap();
    (number("line"), number("offset"))
}

/// The cursor's line of the source and what the status line says of it.
pub fn said(view: &mut EventLoop) -> String {
    let status = status(view);
    let at: Vec<&str> = status.split_whitespace().rev().take(2).collect();
    format!("{} {}", at[1], at[0])
}

/// How a diagram is on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum As {
    Drawing,
    Source,
    /// The row with the node is not on the screen.
    Nowhere,
}

/// How the diagram with the node `name` is on the screen: a source has it in
/// brackets, a drawing in a box.
pub fn node(view: &mut EventLoop, name: &str) -> As {
    let rows = body(view);
    let has = |text: String| rows.iter().any(|row| row.contains(&text));
    let (source, drawing) = (has(format!("[{name}]")), has(format!("│ {name} │")));
    match (source, drawing) {
        (true, false) => As::Source,
        (false, true) => As::Drawing,
        (false, false) => As::Nowhere,
        _ => panic!("{name} is shown twice: {rows:#?}"),
    }
}

/// The frame `width` cells wide with `source` itself in it.
pub fn source_of(source: &str, width: usize) -> Vec<String> {
    let border = frame_of(source, width);
    let mut out = vec![border[0].clone()];
    for line in source.lines() {
        out.push(format!("│ {line:<room$} │", room = width - 4));
    }
    out.push(border.last().unwrap().clone());
    out
}

/// The text marked on each row between the breadcrumbs and the status line,
/// the row from 0. In the cursor mode the cursor's cell is marked too.
pub fn marks(view: &mut EventLoop) -> Vec<(usize, String)> {
    let rows = body(view);
    let mut found = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        let mut last = None;
        for (x, c) in row.chars().enumerate() {
            let cell = (u16::try_from(x).unwrap(), u16::try_from(y + 1).unwrap());
            let style = view.front_end().style_at(cell.0, cell.1).unwrap();
            if !style.reverse {
                continue;
            }
            if last.is_none_or(|last| last + 1 < x) {
                found.push((y, String::new()));
            }
            found.last_mut().unwrap().1.push(c);
            last = Some(x);
        }
    }
    found
}

/// The row of the screen with `text`, from 0 under the breadcrumbs.
#[track_caller]
pub fn row_with(view: &mut EventLoop, text: &str) -> usize {
    let rows = body(view);
    let row = rows.iter().position(|row| row.contains(text));
    row.unwrap_or_else(|| panic!("{text:?} is not on the screen: {rows:#?}"))
}

/// The rows of the screen the frames begin on, from the top.
pub fn tops(view: &mut EventLoop) -> Vec<usize> {
    let rows = body(view);
    let begins = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.contains("┌ mermaid "));
    begins.map(|(row, _)| row).collect()
}

/// All a reader sees, and where the view and the session are.
pub fn all(view: &mut EventLoop) -> Value {
    let marked = marks(view);
    json!({
        "screen": screen(view),
        "marks": marked,
        "view": info(view),
        "cursor": ok(view, "view.cursor", json!({})),
        "location": run(view, "session.info")["location"]["pos"],
    })
}

pub fn reload(v: &mut Viewer, text: &str) {
    std::fs::write(&v.path, text).unwrap();
    let path = v.path.to_str().unwrap().to_owned();
    ok(&mut v.view, "doc.reload", json!({"path": path}));
}
