//! The viewer's name in the terminal title (ext 3, session-title), on
//! the virtual client: `pathlamp: <session name> · <file name>`, written
//! when it changes and never every frame. The virtual client records
//! each title it writes as the bytes a terminal would have been sent
//! ([`Client::titles`]).
//!
//! The session is named `review` as a socket names it
//! (`Session::set_socket`), with a renamer that always succeeds, so that
//! `session.rename` works without a runtime directory.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 10,
};

/// Opens the title sequence (OSC 2).
const OPEN: &str = "\x1b]2;";
/// Ends it: ST.
const ST: &str = "\x1b\\";

/// The OSC 2 sequence for `text`, as a terminal is sent it.
fn osc2(text: &str) -> String {
    format!("{OPEN}{text}{ST}")
}

/// A terminal that shows a window title.
fn capable() -> Caps {
    caps(true)
}

fn caps(title: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            title: Some(title),
            ..Overrides::default()
        },
    )
    .caps
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// A project directory with `lib.rs` (long enough to scroll) and
/// `main.rs`.
fn project() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-title-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let lib: String = (1..=200).map(|n| format!("// line {n}\n")).collect();
    std::fs::write(dir.join("lib.rs"), lib).unwrap();
    std::fs::write(dir.join("main.rs"), "fn main() {}\n").unwrap();
    (tmp, dir)
}

/// A session named `review` whose socket can be renamed to anything.
fn named_session(prepare: impl FnOnce(&mut Session)) -> Session {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    prepare(&mut session);
    session.set_socket(PathBuf::from("/nonexistent/review.sock"), "review".into());
    session.set_renamer(Box::new(|name: &str| {
        Ok(PathBuf::from(format!("/nonexistent/{name}.sock")))
    }));
    session
}

/// A viewer named `review` on `file`, drawn once, with `caps` and the
/// session prepared by `prepare` (an option set) before anything is
/// opened.
fn viewer_with(file: &Path, caps: Caps, prepare: impl FnOnce(&mut Session)) -> EventLoop {
    let session = named_session(prepare);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), SIZE);
    view.open(file.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn viewer(file: &Path) -> EventLoop {
    viewer_with(file, capable(), |_| {})
}

fn titles(view: &EventLoop) -> Vec<String> {
    view.front_end().titles().to_vec()
}

#[test]
fn the_title_is_the_session_name_and_the_file_name_written_once() {
    let (_tmp, dir) = project();
    let mut view = viewer(&dir.join("lib.rs"));
    // More turns and frames change nothing the title shows.
    ok(&mut view, "session.info", json!({}));
    view.draw().unwrap();
    assert_eq!(titles(&view), [osc2("pathlamp: review · lib.rs")]);
}

#[test]
fn a_move_within_the_document_writes_no_title() {
    let (_tmp, dir) = project();
    let mut view = viewer(&dir.join("lib.rs"));
    assert_eq!(titles(&view).len(), 1, "{:?}", titles(&view));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": 1}),
    );
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    ok(&mut view, "view.goto", json!({"target": "top"}));
    assert!(view.front_end().redraw_count() > 1, "the moves were drawn");
    assert_eq!(titles(&view), [osc2("pathlamp: review · lib.rs")]);
}

#[test]
fn opening_another_document_writes_its_title_once() {
    let (_tmp, dir) = project();
    let mut view = viewer(&dir.join("lib.rs"));
    let main = dir.join("main.rs");
    ok(
        &mut view,
        "doc.open",
        json!({"path": main.to_str().unwrap()}),
    );
    ok(&mut view, "session.info", json!({}));
    view.draw().unwrap();
    assert_eq!(
        titles(&view),
        [
            osc2("pathlamp: review · lib.rs"),
            osc2("pathlamp: review · main.rs"),
        ]
    );
}

#[test]
fn renaming_the_session_writes_the_new_title_once() {
    let (_tmp, dir) = project();
    let mut view = viewer(&dir.join("lib.rs"));
    let renamed = ok(&mut view, "session.rename", json!({"name": "other"}));
    assert_eq!(renamed["name"], "other");
    ok(&mut view, "session.info", json!({}));
    view.draw().unwrap();
    assert_eq!(
        titles(&view),
        [
            osc2("pathlamp: review · lib.rs"),
            osc2("pathlamp: other · lib.rs"),
        ]
    );
}

#[test]
fn renaming_the_session_to_its_own_name_writes_no_title() {
    let (_tmp, dir) = project();
    let mut view = viewer(&dir.join("lib.rs"));
    ok(&mut view, "session.rename", json!({"name": "review"}));
    assert_eq!(titles(&view), [osc2("pathlamp: review · lib.rs")]);
}

#[test]
fn a_file_name_holding_esc_bel_a_c1_control_or_st_never_reaches_the_title_raw() {
    let (_tmp, dir) = project();
    let name = "a\x1b]0;pwned\x07b\u{9b}31m\u{9c}c\x1b\\d.rs";
    let file = dir.join(name);
    std::fs::write(&file, "fn hostile() {}\n").unwrap();
    let view = viewer(&file);
    let titles = titles(&view);
    assert_eq!(titles.len(), 1, "{titles:?}");
    let text = titles[0]
        .strip_prefix(OPEN)
        .and_then(|rest| rest.strip_suffix(ST))
        .unwrap_or_else(|| panic!("one OSC 2 ended by ST: {titles:?}"));
    assert!(
        !text.chars().any(char::is_control),
        "a control character in the title: {titles:?}"
    );
    assert!(text.starts_with("pathlamp: review · a"), "{titles:?}");
    assert!(text.ends_with("d.rs"), "{titles:?}");
}

/// What a terminal described by `term` in the environment can do, as
/// detection finds it.
fn caps_of(term: &str) -> Caps {
    let env = |name: &str| (name == "TERM").then(|| term.to_owned());
    detect(
        &env,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

#[test]
fn a_terminal_without_title_support_gets_no_title() {
    let (_tmp, dir) = project();
    let file = dir.join("lib.rs");
    // The control: an xterm gets the title.
    let xterm = viewer_with(&file, caps_of("xterm-256color"), |_| {});
    assert_eq!(titles(&xterm), [osc2("pathlamp: review · lib.rs")]);
    for term in ["vt100", "dumb"] {
        let mut view = viewer_with(&file, caps_of(term), |_| {});
        ok(&mut view, "session.rename", json!({"name": "other"}));
        assert_eq!(titles(&view), Vec::<String>::new(), "{term}");
    }
    let mut view = viewer_with(&file, caps(false), |_| {});
    ok(&mut view, "session.rename", json!({"name": "other"}));
    assert_eq!(titles(&view), Vec::<String>::new(), "caps.title false");
}

#[test]
fn view_title_false_writes_no_title() {
    let (_tmp, dir) = project();
    let file = dir.join("lib.rs");
    let mut view = viewer_with(&file, capable(), |session| {
        session
            .dispatch("config.set", json!({"name": "view.title", "value": false}))
            .unwrap();
    });
    ok(&mut view, "session.rename", json!({"name": "other"}));
    let main = dir.join("main.rs");
    ok(
        &mut view,
        "doc.open",
        json!({"path": main.to_str().unwrap()}),
    );
    assert_eq!(titles(&view), Vec::<String>::new());
}
