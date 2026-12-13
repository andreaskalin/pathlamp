//! Joined soft breaks on the virtual client: the cursor's source line,
//! following a link after a joined break, and `view.join_lines` read at
//! start and on every change.
//!
//! The viewer is 40 columns by 8 rows: the breadcrumbs bar, 6 rows of
//! document and the status line.

use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// A heading, a blank line, and a paragraph of three source lines
/// (3 to 5): the first two fill 39 columns joined.
const TEXT: &str = "# T\n\
                    \n\
                    aaaa bbbb cccc dddd\n\
                    eeee ffff gggg hhhh\n\
                    iiii jjjj\n";

/// A directory with `start.md` holding `text` and `a.md`; returns the
/// path of `start.md`.
fn files(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-join-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("a.md"), "# a\n").unwrap();
    let start = dir.join("start.md");
    std::fs::write(&start, text).unwrap();
    (tmp, start)
}

/// A view of `text` in `session`, first frame drawn.
fn viewing_in(session: Session, text: &str) -> (EventLoop, tempfile::TempDir) {
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let size = Size {
        width: 40,
        height: 8,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), size);
    let (tmp, path) = files(text);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn viewing(text: &str) -> (EventLoop, tempfile::TempDir) {
    viewing_in(Session::with_extensions(&[pathlamp_tui::register]), text)
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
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
    answer.try_recv().unwrap().unwrap()
}

/// The document rows, trailing blanks trimmed.
fn rows(event_loop: &mut EventLoop) -> Vec<String> {
    let screen = ok(event_loop, "view.render", json!({}));
    let lines = screen["lines"].as_array().unwrap();
    lines[1..lines.len() - 1]
        .iter()
        .map(|l| l.as_str().unwrap().trim_end().to_owned())
        .collect()
}

/// The cursor's source line, as `view.info` reports it.
fn cursor(event_loop: &mut EventLoop) -> u64 {
    ok(event_loop, "view.info", json!({}))["cursor"]
        .as_u64()
        .unwrap()
}

/// Moves the cursor `count` layout lines down: the document is shorter
/// than the screen, so only the cursor moves.
fn down(event_loop: &mut EventLoop, count: i64) {
    ok(
        event_loop,
        "view.scroll",
        json!({"unit": "line", "count": count}),
    );
}

const JOINED: [&str; 4] = [
    "# T",
    "",
    "aaaa bbbb cccc dddd eeee ffff gggg hhhh",
    "iiii jjjj",
];

const KEPT: [&str; 5] = [
    "# T",
    "",
    "aaaa bbbb cccc dddd",
    "eeee ffff gggg hhhh",
    "iiii jjjj",
];

#[test]
fn a_cursor_on_a_joined_line_reports_the_source_line_of_its_text() {
    let (mut view, _tmp) = viewing(TEXT);
    assert_eq!(rows(&mut view)[..4], JOINED);
    down(&mut view, 2);
    assert_eq!(cursor(&mut view), 3, "the joined line starts on line 3");
    down(&mut view, 1);
    assert_eq!(cursor(&mut view), 5, "the wrapped rest starts on line 5");
}

#[test]
fn a_link_that_starts_after_a_joined_soft_break_is_followed_to_its_target() {
    let (mut view, _tmp) = viewing("see the\n[link](a.md) here\n");
    assert_eq!(rows(&mut view)[0], "see the link here");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    let followed = ok(&mut view, "view.follow", json!({}));
    let path = followed["location"]["path"].as_str().unwrap();
    assert!(path.ends_with("/a.md"), "{path}");
}

#[test]
fn join_lines_is_read_when_the_view_starts() {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session
        .dispatch(
            "config.set",
            json!({"name": "view.join_lines", "value": false}),
        )
        .unwrap();
    let (mut view, _tmp) = viewing_in(session, TEXT);
    assert_eq!(rows(&mut view)[..5], KEPT);
}

#[test]
fn config_set_and_toggle_lay_the_view_out_again_on_the_same_line() {
    let (mut view, _tmp) = viewing(TEXT);
    down(&mut view, 3);
    assert_eq!(cursor(&mut view), 5);
    ok(
        &mut view,
        "config.set",
        json!({"name": "view.join_lines", "value": false}),
    );
    assert_eq!(rows(&mut view)[..5], KEPT);
    assert_eq!(cursor(&mut view), 5, "the cursor stays on its source line");
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.join_lines"}),
    );
    assert_eq!(rows(&mut view)[..4], JOINED);
    assert_eq!(cursor(&mut view), 5);
}

#[test]
fn a_config_file_is_read_at_start_and_again_by_config_reload() {
    use pathlamp_core::config_files::{ConfigSpec, load};
    let (_tmp, start) = files("");
    let file = start.with_file_name("config.toml");
    std::fs::write(&file, "view.join_lines = false\n").unwrap();
    let config = load(ConfigSpec {
        file: Some(file.clone()),
        ..ConfigSpec::default()
    });
    let session = Session::with_config(&[pathlamp_tui::register], config);
    let (mut view, _tmp) = viewing_in(session, TEXT);
    assert_eq!(rows(&mut view)[..5], KEPT);
    std::fs::write(&file, "view.join_lines = true\n").unwrap();
    ok(&mut view, "config.reload", json!({}));
    assert_eq!(rows(&mut view)[..4], JOINED);
}
