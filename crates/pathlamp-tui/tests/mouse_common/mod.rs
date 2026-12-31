//! Shared by the mouse navigation tests: a viewer on the virtual client
//! with mouse reporting on, mouse events fed to the loop with 1-based
//! cell coordinates (as the terminal reports them), and the commands to
//! read the state back.
//!
//! The mouse event the loop accepts is `Event::Mouse(Mouse)` of
//! `pathlamp_core::runtime`: a click, a drag or a wheel tick, with the
//! cells it happened at. A mouse that is turning is the terminal's job;
//! the loop is given gestures.
#![allow(dead_code)]

#[path = "../no_watch/mod.rs"]
pub mod no_watch;

#[path = "../../../../test-support/whole_file.rs"]
mod whole_file;

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;
pub use whole_file::read_whole;

/// Capabilities with a mouse (`mouse`), or a terminal that cannot report one.
pub fn caps(mouse: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            mouse: Some(mouse),
            ..Overrides::default()
        },
    )
    .caps
}

/// A fresh directory with `other.md` (the link target) and `third.md` in it.
pub fn workdir() -> TempDir {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-mouse-nav-")
        .tempdir()
        .unwrap();
    std::fs::write(dir.path().join("other.md"), "# Other\n\nbody of other\n").unwrap();
    std::fs::write(dir.path().join("third.md"), "# Third\n\nbody of third\n").unwrap();
    dir
}

/// `name` in a fresh directory holding `text`; the directory goes with
/// the returned handle.
pub fn file(name: &str, text: &str) -> (TempDir, PathBuf) {
    let dir = workdir();
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

pub fn viewing_path(path: &Path, size: Size, mouse: bool) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(mouse)), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    read_whole(&mut event_loop);
    event_loop.draw().unwrap();
    event_loop
}

/// A viewer on `text` saved as `name`.
pub fn viewing_file(name: &str, text: &str, size: Size, mouse: bool) -> (EventLoop, TempDir) {
    let (dir, path) = file(name, text);
    (viewing_path(&path, size, mouse), dir)
}

/// A viewer on `text` saved as `doc.md`, mouse reporting on.
pub fn viewing(text: &str, width: u16, height: u16) -> (EventLoop, TempDir) {
    viewing_file("doc.md", text, Size { width, height }, true)
}

pub fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    answer
        .try_recv()
        .unwrap()
        .map_err(|error| serde_json::to_value(error).unwrap())
}

pub fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

/// A key as the terminal delivers it (so that the message line is
/// reported on, which `keys.feed` does not do).
pub fn key(event_loop: &mut EventLoop, notation: &str) {
    event_loop
        .sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
    event_loop.turn().unwrap();
}

pub fn mouse(event_loop: &mut EventLoop, event: Mouse) {
    event_loop.sender().send(Event::Mouse(event)).unwrap();
    event_loop.turn().unwrap();
}

/// A left click at the 1-based cell (`col`, `row`).
pub fn click(event_loop: &mut EventLoop, col: u16, row: u16) {
    click_with(event_loop, MouseButton::Left, col, row);
}

pub fn click_with(event_loop: &mut EventLoop, button: MouseButton, col: u16, row: u16) {
    mouse(event_loop, Mouse::Click { button, col, row });
}

pub fn wheel(event_loop: &mut EventLoop, down: bool, col: u16, row: u16) {
    mouse(event_loop, Mouse::Wheel { down, col, row });
}

pub fn screen(event_loop: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(event_loop, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The 1-based cell of the first character of the first occurrence of
/// `needle` on the screen, `skip` characters in.
pub fn cell_of(event_loop: &mut EventLoop, needle: &str, skip: usize) -> (u16, u16) {
    let lines = screen(event_loop);
    // The breadcrumbs last: they have the name of a temporary directory, in
    // which chance may have put a short needle.
    let rows = || lines.iter().enumerate();
    for (row, line) in rows().skip(1).chain(rows().take(1)) {
        if let Some(byte) = line.find(needle) {
            let col = line[..byte].chars().count() + skip;
            return (
                u16::try_from(col + 1).unwrap(),
                u16::try_from(row + 1).unwrap(),
            );
        }
    }
    panic!("{needle:?} is not on the screen: {lines:#?}");
}

pub fn status(event_loop: &mut EventLoop) -> String {
    screen(event_loop).last().unwrap().clone()
}

pub fn info(event_loop: &mut EventLoop) -> Value {
    ok(event_loop, "view.info", json!({}))
}

pub fn cursor(event_loop: &mut EventLoop) -> u64 {
    info(event_loop)["cursor"].as_u64().unwrap()
}

pub fn top(event_loop: &mut EventLoop) -> u64 {
    info(event_loop)["top"].as_u64().unwrap()
}

/// The file name of the session's current document.
pub fn current(event_loop: &mut EventLoop) -> String {
    let path = ok(event_loop, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    Path::new(&path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

pub fn focus(event_loop: &mut EventLoop) -> String {
    ok(event_loop, "pane.list", json!({}))["focus"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Everything a click is allowed to change, for comparing two viewers
/// or a viewer with itself: the screen, the view, the session's current
/// document and its history, the focus.
pub fn state(event_loop: &mut EventLoop) -> Value {
    json!({
        "screen": screen(event_loop),
        "view": info(event_loop),
        "doc": ok(event_loop, "doc.info", json!({})),
        "history": ok(event_loop, "nav.history", json!({})),
        "panes": ok(event_loop, "pane.list", json!({})),
    })
}

/// A viewer fed a key sequence: `j` presses.
pub fn presses(event_loop: &mut EventLoop, notation: &str, times: usize) {
    for _ in 0..times {
        key(event_loop, notation);
    }
}

/// The terminal tells that the pane lost the focus (`ESC [ O`, mode 1004).
/// A terminal that has told of the focus is one in which a click ends a
/// selection; a loss of it guards no click, as a return does.
pub fn focus_lost(event_loop: &mut EventLoop) {
    let mut decoder = pathlamp_term::input::Decoder::default();
    decoder.feed(b"\x1b[O");
    for token in decoder {
        use pathlamp_term::input::{Input, Token};
        let input = match token {
            Token::FocusIn => Input::FocusIn,
            Token::FocusOut => Input::FocusOut,
            _ => continue,
        };
        if let Some(event) = pathlamp_tui::input::loop_event(input) {
            event_loop.sender().send(event).unwrap();
            event_loop.turn().unwrap();
        }
    }
}
