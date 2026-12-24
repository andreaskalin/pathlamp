//! A scroll that leaves the cursor on its line leaves the session on the
//! match of the search, with the cursor mode off, as in vim
//! (resize-keeps-match, release 2).

mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use mouse_select_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use resize_match_common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

#[test]
fn a_scroll_that_leaves_the_cursor_on_its_line_keeps_the_match() {
    let text = text();
    let (mut view, _dir) = on_match(&text, "a.txt", false, 2);
    let top = told_top(&mut view);
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": -1 }),
    );
    assert_ne!(told_top(&mut view), top, "the fixture: it scrolled");
    assert_eq!(offset(&mut view), match_at(&text, 2));
    key(&mut view, "n");
    assert_eq!(offset(&mut view), match_at(&text, 3));
}

/// On match 2 with the lines chopped, scrolled 30 columns to the right.
fn scrolled_sideways(text: &str) -> (EventLoop, TempDir) {
    let (mut view, dir) = on_match(text, "a.txt", false, 2);
    ok(&mut view, "config.toggle", json!({ "name": "view.wrap" }));
    ok(&mut view, "view.hscroll", json!({ "count": 30 }));
    (view, dir)
}

fn hscroll(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["hscroll"].clone()
}

#[test]
fn a_scroll_sideways_keeps_the_match() {
    let text = text();
    let (mut view, _dir) = scrolled_sideways(&text);
    assert_eq!(hscroll(&mut view), json!(30), "the fixture: it scrolled");
    assert_eq!(offset(&mut view), match_at(&text, 2));
    key(&mut view, "n");
    assert_eq!(offset(&mut view), match_at(&text, 3));
}

/// A screen so wide that the lines reach less far takes scroll back, and
/// a reload is what tells the session.
#[test]
fn a_wider_screen_scrolled_less_and_then_a_reload_keep_the_match() {
    let text = text();
    let (mut view, dir) = scrolled_sideways(&text);
    let path = dir.path().join("a.txt");
    std::fs::write(&path, format!("{text}one more line\n")).unwrap();
    let (width, height) = (90, HEIGHT);
    send(&mut view, Event::Resize(Size { width, height }));
    ok(&mut view, "doc.reload", json!({ "path": path }));
    assert_eq!(offset(&mut view), match_at(&text, 2));
    let shown = hscroll(&mut view).as_u64().unwrap();
    assert!((1..30).contains(&shown), "scrolled {shown}");
}
