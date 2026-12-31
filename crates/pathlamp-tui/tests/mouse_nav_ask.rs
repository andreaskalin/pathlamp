//! The mouse while a question is open (`nav.external_open = ask`, the
//! `ask` key context): a click or a wheel tick does nothing. It does
//! not answer the question, follows nothing, places no cursor and
//! scrolls nothing; the question stays for the keyboard.
//!
//! Each test has the same gesture do its work in a viewer with no
//! question open, so that doing nothing is not all it can do.

mod mouse_common;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

const URL: &str = "https://example.com/x";

fn doc() -> (tempfile::TempDir, PathBuf) {
    let tail: String = (1..=40).map(|n| format!("line {n}\n\n")).collect();
    file(
        "doc.md",
        &format!("# Title\n\nSee [web]({URL}) and [other](other.md).\n\nplain text\n\n{tail}"),
    )
}

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
    truncated: bool,
}

/// A test-only `clip.copy` that records the text, as in `yank.rs`.
fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            COPIED.with(|copied| copied.borrow_mut().push(params.text.clone()));
            Ok(Sent {
                bytes: params.text.len(),
                truncated: false,
            })
        },
    )
}

fn copied() -> Vec<String> {
    COPIED.with(|copied| copied.borrow().clone())
}

/// A viewer on the document whose policy is `ask`.
fn asking(path: &Path) -> EventLoop {
    COPIED.with(|copied| copied.borrow_mut().clear());
    let session = Session::with_extensions(&[pathlamp_tui::register, stand_in_clip_copy]);
    let size = Size {
        width: 60,
        height: 20,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(
        &mut view,
        "config.set",
        json!({"name": "nav.external_open", "value": "ask"}),
    );
    view
}

/// The viewer with the question about the URL open, asked with `enter`.
fn asked(path: &Path) -> EventLoop {
    let mut view = asking(path);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    key(&mut view, "enter");
    assert!(status(&mut view).contains("y/n"), "{}", status(&mut view));
    view
}

#[test]
fn a_click_on_an_external_link_asks_as_enter_does() {
    let (_tmp, path) = doc();
    let mut twin = asked(&path);
    let mut expected = state(&mut twin);
    // The click moved the cursor, so no link is chosen; `enter` kept it.
    assert_eq!(expected["panes"]["context"], "link", "premise");
    expected["panes"]["context"] = json!("document");

    let mut view = asking(&path);
    let (col, row) = cell_of(&mut view, "web", 1);
    click(&mut view, col, row);

    assert!(status(&mut view).contains("y/n"), "{}", status(&mut view));
    assert_eq!(state(&mut view), expected);
    assert_eq!(copied(), Vec::<String>::new(), "asked, not copied");
    key(&mut view, "y");
    assert_eq!(copied(), [URL], "the keyboard answers");
}

#[test]
fn a_click_on_text_does_nothing_while_the_question_is_open_and_places_the_cursor_after_it() {
    let (_tmp, path) = doc();
    let mut view = asked(&path);
    let open = state(&mut view);
    let (col, row) = cell_of(&mut view, "plain", 1);

    click(&mut view, col, row);

    assert_eq!(state(&mut view), open, "no cursor move, the question stays");
    assert_eq!(copied(), Vec::<String>::new(), "a click is not a yes");
    key(&mut view, "n");
    assert!(!status(&mut view).contains("y/n"));
    click(&mut view, col, row);
    assert_eq!(
        cursor(&mut view),
        5,
        "with no question it places the cursor"
    );
}

#[test]
fn a_click_on_a_link_does_nothing_while_the_question_is_open_and_follows_after_it() {
    let (_tmp, path) = doc();
    let mut view = asked(&path);
    let open = state(&mut view);
    let (web_col, row) = cell_of(&mut view, "web", 1);
    let (other_col, _) = cell_of(&mut view, "other", 1);

    click(&mut view, web_col, row);
    click(&mut view, other_col, row);

    assert_eq!(state(&mut view), open, "nothing is followed or asked again");
    assert_eq!(copied(), Vec::<String>::new());
    assert_eq!(current(&mut view), "doc.md");
    key(&mut view, "n");
    click(&mut view, other_col, row);
    assert_eq!(
        current(&mut view),
        "other.md",
        "with no question it follows"
    );
}

#[test]
fn a_click_in_the_status_row_where_the_question_is_drawn_does_not_answer_it() {
    let (_tmp, path) = doc();
    let mut view = asked(&path);
    let open = state(&mut view);
    for col in [1, 6, 30, 60] {
        click(&mut view, col, 20);
    }
    assert_eq!(state(&mut view), open);
    assert_eq!(copied(), Vec::<String>::new());
    // The gesture is not dead: the same viewer scrolls once answered.
    key(&mut view, "n");
    let answered = state(&mut view);
    wheel(&mut view, true, 6, 10);
    assert_ne!(state(&mut view), answered);
}

#[test]
fn a_wheel_tick_does_nothing_while_the_question_is_open_and_scrolls_after_it() {
    let (_tmp, path) = doc();
    let mut view = asked(&path);
    let open = state(&mut view);
    let before = cursor(&mut view);

    wheel(&mut view, true, 10, 8);
    wheel(&mut view, false, 10, 8);
    wheel(&mut view, true, 10, 8);

    assert_eq!(state(&mut view), open);
    assert_eq!(copied(), Vec::<String>::new());
    key(&mut view, "n");
    wheel(&mut view, true, 10, 8);
    assert_eq!(cursor(&mut view), before + 1, "with no question it scrolls");
}
