//! A link followed leaves the session's place in its line as it is, so
//! that going back is to the match of the search, not to the start of its
//! line (resize-keeps-match, release 2). The cursor mode is off.

mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use mouse_select_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use resize_match_common::*;
use serde_json::json;
use tempfile::TempDir;

/// A match and a link to `target` on the same row, on the last page.
fn text(target: &str) -> String {
    let filler = "Some filler text.\n\n".repeat(12);
    format!("# Title\n\n{filler}alpha beta word [link]({target}) gamma\n\n## End\n")
}

/// On the match, with the link focused; `b.md` is there to go to.
fn on_link(text: &str) -> (EventLoop, TempDir) {
    let (mut view, dir) = on_match(text, "a.md", false, 0);
    std::fs::write(dir.path().join("b.md"), "# B\n").unwrap();
    focus(&mut view);
    (view, dir)
}

fn focus(view: &mut EventLoop) {
    let next = json!({ "target": "link", "direction": "next" });
    ok(view, "view.goto", next);
}

/// Another size, and nothing after it that would tell the session.
fn only_resize(view: &mut EventLoop) {
    let (width, height) = (40, 16);
    send(view, Event::Resize(Size { width, height }));
}

#[track_caller]
fn back_to_the_match(view: &mut EventLoop, text: &str) {
    ok(view, "view.follow", json!({}));
    assert_eq!(offset(view), 0, "the fixture: in b.md");
    ok(view, "nav.back", json!({}));
    assert_eq!(offset(view), match_at(text, 0));
}

#[test]
fn back_from_a_link_is_to_the_match() {
    let text = text("b.md");
    let (mut view, _dir) = on_link(&text);
    back_to_the_match(&mut view, &text);
}

#[test]
fn back_from_a_link_followed_after_a_resize_is_to_the_match() {
    let text = text("b.md");
    let (mut view, _dir) = on_link(&text);
    only_resize(&mut view);
    back_to_the_match(&mut view, &text);
}

/// It leads nowhere the session goes: the place is told, and stays.
#[test]
fn an_external_link_followed_after_a_resize_keeps_the_match() {
    let text = text("https://example.com/");
    let (mut view, _dir) = on_link(&text);
    only_resize(&mut view);
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(offset(&mut view), match_at(&text, 0));
}
