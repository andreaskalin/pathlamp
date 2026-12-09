//! Text the client draws on one row holds what `codeless_text::
//! sanitise_line` gives (release 2, sanitise-line), seen through
//! `view.render` on the virtual client: the status line's path and
//! message, the breadcrumbs bar's file name and heading, and the
//! external URL policy's question and refusal (`external.rs`).
//!
//! The hostile text holds ESC (a CSI), U+202E (right-to-left override)
//! and U+E0041 (TAG LATIN CAPITAL LETTER A). On one row each becomes
//! one U+FFFD. This crate does not depend on `codeless-text`, so the
//! expected forms are written out.

use std::cell::RefCell;
use std::path::Path;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// ESC, U+202E and U+E0041 in a name.
const HOSTILE: &str = "a\u{1b}[2Jb\u{202e}c\u{e0041}d";
/// [`HOSTILE`] as one row shows it.
const SHOWN: &str = "a\u{fffd}[2Jb\u{fffd}c\u{fffd}d";

/// The characters that must never be drawn raw.
const BAD: [char; 3] = ['\u{1b}', '\u{202e}', '\u{e0041}'];

fn assert_none_raw(row: &str) {
    for bad in BAD {
        assert!(!row.contains(bad), "{bad:?} raw in {row:?}");
    }
}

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
        .prefix("codeless-tui-sanitise-line-")
        .tempdir()
        .unwrap()
}

/// A session extension: what registers commands.
type Extension = fn(&mut Registry) -> Result<(), RegisterError>;

fn viewing_with(extensions: &[Extension], path: &Path, width: u16, height: u16) -> EventLoop {
    let session = Session::with_extensions(extensions);
    let size = Size { width, height };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn viewing(path: &Path) -> EventLoop {
    viewing_with(&[codeless_tui::register], path, 200, 8)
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
    serde_json::from_value(ok(event_loop, "view.render", json!({}))["lines"].clone()).unwrap()
}

fn status(event_loop: &mut EventLoop) -> String {
    screen(event_loop).pop().unwrap()
}

// A status message and the status line's path.

#[test]
fn a_status_message_shows_as_sanitise_line_shows_it() {
    let tmp = directory();
    let path = tmp.path().join("doc.md");
    std::fs::write(&path, "text\n").unwrap();
    let mut view = viewing(&path);
    view.view_mut()
        .set_message(Some(format!("message {HOSTILE} end")));
    // Any command draws the frame.
    ok(&mut view, "view.info", json!({}));
    let row = status(&mut view);
    assert_none_raw(&row);
    assert!(row.contains(&format!("message {SHOWN} end")), "{row:?}");
}

#[test]
fn a_file_name_in_the_status_line_shows_as_sanitise_line_shows_it() {
    let tmp = directory();
    let path = tmp.path().join(format!("{HOSTILE}.md"));
    std::fs::write(&path, "text\n").unwrap();
    let mut view = viewing(&path);
    let row = status(&mut view);
    assert_none_raw(&row);
    assert!(row.contains(&format!("{SHOWN}.md")), "{row:?}");
}

#[test]
fn a_path_set_for_the_status_line_shows_as_sanitise_line_shows_it() {
    let tmp = directory();
    let path = tmp.path().join("doc.md");
    std::fs::write(&path, "text\n").unwrap();
    let mut view = viewing(&path);
    view.view_mut().set_path(Some(format!("{HOSTILE}.md")));
    ok(&mut view, "view.info", json!({}));
    let row = status(&mut view);
    assert_none_raw(&row);
    assert!(row.starts_with(&format!(" {SHOWN}.md")), "{row:?}");
}

// The breadcrumbs bar.

#[test]
fn a_file_name_in_the_breadcrumbs_bar_shows_as_sanitise_line_shows_it() {
    let tmp = directory();
    let path = tmp.path().join(format!("{HOSTILE}.md"));
    std::fs::write(&path, "# Plain\n\ntext\n").unwrap();
    let mut view = viewing(&path);
    let bar = screen(&mut view).remove(0);
    assert_none_raw(&bar);
    assert!(
        bar.contains(&format!("{SHOWN}.md  \u{b7}  Plain")),
        "{bar:?}"
    );
}

#[test]
fn a_heading_in_the_breadcrumbs_bar_shows_as_sanitise_line_shows_it() {
    let tmp = directory();
    let path = tmp.path().join("doc.md");
    std::fs::write(&path, "# Head b\u{202e}c\u{e0041}d end\n\ntext\n").unwrap();
    let mut view = viewing(&path);
    let bar = screen(&mut view).remove(0);
    assert_none_raw(&bar);
    assert!(
        bar.ends_with("doc.md  \u{b7}  Head b\u{fffd}c\u{fffd}d end"),
        "{bar:?}"
    );
}

// The external URL policy: the URL is drawn on the status row.

thread_local! {
    /// The texts the recording `clip.copy` was given on this thread.
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
}

/// A `clip.copy` that records the text and succeeds.
fn recording(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Records the text (a test double).",
        ),
        |params: CopyParams| {
            COPIED.with(|c| c.borrow_mut().push(params.text.clone()));
            Ok::<_, Error>(Sent {
                bytes: params.text.len(),
            })
        },
    )
}

fn copied() -> Vec<String> {
    COPIED.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// A view of a document whose one link is to `url`, written with
/// numeric character references, and a recording `clip.copy`.
fn viewing_link(url: &str) -> (EventLoop, tempfile::TempDir) {
    COPIED.with(|c| c.borrow_mut().clear());
    let mut text = String::from("[x](<");
    for c in url.chars() {
        if c.is_ascii_graphic() {
            text.push(c);
        } else {
            text.push_str(&format!("&#{};", u32::from(c)));
        }
    }
    text.push_str(">)\n");
    let tmp = directory();
    let path = tmp.path().join("start.md");
    std::fs::write(&path, text).unwrap();
    (
        viewing_with(&[codeless_tui::register, recording], &path, 200, 8),
        tmp,
    )
}

const URL: &str = "https://evil.example/a\u{1b}[2Jb\u{202e}c\u{e0041}d";
const URL_SHOWN: &str = "https://evil.example/a\u{fffd}[2Jb\u{fffd}c\u{fffd}d";
const TAG_URL: &str = "https://evil.example/a\u{e0041}b";
const TAG_URL_SHOWN: &str = "https://evil.example/a\u{fffd}b";

fn follow(view: &mut EventLoop) {
    ok(view, "keys.feed", json!({ "keys": "tab" }));
    ok(view, "keys.feed", json!({ "keys": "enter" }));
}

#[test]
fn the_url_the_link_gives_still_holds_the_hostile_characters() {
    let (mut view, _tmp) = viewing_link(URL);
    ok(&mut view, "keys.feed", json!({ "keys": "tab" }));
    ok(
        &mut view,
        "config.set",
        json!({ "name": "nav.external_open", "value": "ask" }),
    );
    let followed = ok(&mut view, "view.follow", json!({}));
    assert_eq!(followed["kind"], "external");
    assert_eq!(followed["url"], URL, "the fixture reaches the policy whole");
}

#[test]
fn a_url_with_a_tag_character_is_refused_and_shown_as_sanitise_line_shows_it() {
    for (url, shown) in [(TAG_URL, TAG_URL_SHOWN), (URL, URL_SHOWN)] {
        let (mut view, _tmp) = viewing_link(url);
        follow(&mut view);
        assert_eq!(copied(), Vec::<String>::new(), "{url:?}");
        let row = status(&mut view);
        assert_none_raw(&row);
        assert!(row.contains(&format!("refused: {shown} ")), "{row:?}");
    }
}

#[test]
fn the_ask_question_shows_the_url_as_sanitise_line_shows_it() {
    for (url, shown) in [(TAG_URL, TAG_URL_SHOWN), (URL, URL_SHOWN)] {
        let (mut view, _tmp) = viewing_link(url);
        ok(
            &mut view,
            "config.set",
            json!({ "name": "nav.external_open", "value": "ask" }),
        );
        follow(&mut view);
        let row = status(&mut view);
        assert_none_raw(&row);
        assert!(row.contains(&format!("copy {shown}? y/n")), "{row:?}");
        ok(&mut view, "keys.feed", json!({ "keys": "y" }));
        assert_eq!(copied(), Vec::<String>::new(), "{url:?}");
        let row = status(&mut view);
        assert_none_raw(&row);
        assert!(row.contains(&format!("refused: {shown}")), "{row:?}");
    }
}
