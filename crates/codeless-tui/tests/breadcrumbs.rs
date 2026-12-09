//! The breadcrumbs bar on the virtual client: the first row of the
//! screen, drawn from `nav.breadcrumbs`.

use std::path::PathBuf;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A fresh directory of this test.
fn directory() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("codeless-tui-crumbs-")
        .tempdir()
        .unwrap()
}

fn viewing(path: &std::path::Path, width: u16, height: u16, glyphs: Glyphs) -> EventLoop {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size { width, height };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop.open(path.to_str().unwrap(), glyphs).unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn screen(event_loop: &mut EventLoop) -> Vec<String> {
    ok(event_loop, "view.render", json!({}))["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap().to_owned())
        .collect()
}

/// The strip `nav.breadcrumbs` calls for, in the Unicode glyphs, when
/// it all fits.
fn strip(event_loop: &mut EventLoop) -> String {
    let crumbs = ok(event_loop, "nav.breadcrumbs", json!({}));
    let names = |list: &str, field: &str| {
        crumbs[list]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item[field].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
            .join(" \u{203a} ")
    };
    let mut text = names("segments", "name");
    if !crumbs["heading_trail"].as_array().unwrap().is_empty() {
        text.push_str("  \u{b7}  ");
        text.push_str(&names("heading_trail", "text"));
    }
    text
}

/// `a.md`, `b.md` and `c.md` each link to the next, under headings.
fn chain() -> (tempfile::TempDir, PathBuf) {
    let tmp = directory();
    let dir = tmp.path().join("docs");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, next) in [("a", "b"), ("b", "c"), ("c", "a")] {
        let text = format!("# Doc {name}\n\n## Part\n\n[next]({next}.md)\n");
        std::fs::write(dir.join(format!("{name}.md")), text).unwrap();
    }
    let start = dir.join("a.md");
    (tmp, start)
}

#[test]
fn the_strip_is_the_first_row_above_the_document_text() {
    let (_tmp, chain) = chain();
    let mut view = viewing(&chain, 200, 8, Glyphs::Unicode);
    let lines = screen(&mut view);
    assert!(
        lines[0]
            .trim_start()
            .ends_with("docs \u{203a} a.md  \u{b7}  Doc a"),
        "{lines:?}"
    );
    assert_eq!(lines[0].trim_start(), strip(&mut view));
    assert!(lines[1].contains("Doc a"), "{lines:?}");
    assert!(
        lines[7].contains("a.md"),
        "the status line is last: {lines:?}"
    );
}

#[test]
fn the_ascii_glyph_set_draws_ascii_separators() {
    let (_tmp, chain) = chain();
    let mut view = viewing(&chain, 200, 8, Glyphs::Ascii);
    let first = screen(&mut view).remove(0);
    assert!(
        first.trim_start().ends_with("docs > a.md  |  Doc a"),
        "{first}"
    );
    assert!(first.is_ascii(), "{first}");
}

#[test]
fn the_strip_follows_the_cursor_under_another_heading() {
    let (_tmp, chain) = chain();
    let mut view = viewing(&chain, 200, 12, Glyphs::Unicode);
    let before = screen(&mut view)[0].clone();
    assert!(before.ends_with("Doc a"), "{before}");
    ok(&mut view, "view.goto", json!({"target": "line"}));
    let after = screen(&mut view)[0].clone();
    assert!(after.ends_with("Doc a \u{203a} Part"), "{after}");
    assert_eq!(after.trim_start(), strip(&mut view));
}

#[test]
fn after_each_of_three_follows_the_strip_is_what_nav_breadcrumbs_returns() {
    let (_tmp, chain) = chain();
    let mut view = viewing(&chain, 200, 12, Glyphs::Unicode);
    for expected in ["b.md", "c.md", "a.md"] {
        ok(&mut view, "keys.feed", json!({"keys": "tab"}));
        ok(&mut view, "view.follow", json!({}));
        let first = screen(&mut view).remove(0);
        assert_eq!(first.trim_start(), strip(&mut view));
        assert!(first.contains(expected), "{first}");
    }
}

#[test]
fn view_info_rows_are_the_screen_less_the_bar_and_the_status_line() {
    let dir = directory();
    let path = dir.path().join("long.md");
    let text: String = (1..=60).map(|n| format!("line {n}\n\n")).collect();
    std::fs::write(&path, text).unwrap();
    let mut view = viewing(&path, 40, 12, Glyphs::Unicode);
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["size"]["rows"], 12);
    assert_eq!(info["document"]["rows"], 10);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": 1}),
    );
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["top"], 10, "a page is the document's 10 rows: {info}");
}

#[test]
fn a_long_chain_keeps_the_document_and_the_innermost_heading_visible() {
    let (_tmp, chain) = chain();
    let mut view = viewing(&chain, 24, 8, Glyphs::Unicode);
    let first = screen(&mut view).remove(0);
    assert!(first.chars().count() <= 24, "{first}");
    assert!(first.starts_with(" \u{2026}"), "{first}");
    assert!(first.trim_end().ends_with("Doc a"), "{first}");
}

#[test]
fn names_with_escape_bytes_never_reach_the_screen_raw() {
    let tmp = directory();
    let dir = tmp.path().join("d\u{1b}[31mir");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("n\u{1b}]0;x\u{7}.md");
    std::fs::write(&path, "# Head\u{1b}[2Jing\n\ntext\n").unwrap();
    let mut view = viewing(&path, 200, 8, Glyphs::Unicode);
    let first = screen(&mut view).remove(0);
    assert!(!first.chars().any(char::is_control), "{first:?}");
    assert!(first.contains("d\u{fffd}[31mir"), "{first:?}");
    assert!(first.contains("Head"), "{first:?}");
}
