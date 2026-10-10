//! The mouse state in the status line on the virtual client: `mouse`
//! when reporting is on, `mouse off` when it is released, `no mouse`
//! when the terminal or the session cannot report it at all. The
//! indicator sits left of the position and gives way before it.

use std::path::PathBuf;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps(mouse: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            mouse: Some(mouse),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing(mouse: bool, width: u16) -> EventLoop {
    let dir = std::env::temp_dir().join(format!("codeless-tui-mouse-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path: PathBuf = dir.join(format!("doc-{mouse}-{width}.md"));
    std::fs::write(&path, "one\n\ntwo\n\nthree\n").unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size { width, height: 8 };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(mouse)), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.view_mut().set_path(Some("story.md".to_owned()));
    event_loop.draw().unwrap();
    event_loop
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

fn status(event_loop: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(event_loop, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

/// Tells the view the mouse changed, as a `term.mouse` call would.
fn set_mouse(event_loop: &mut EventLoop, on: bool) {
    event_loop.front_end_mut().set_virtual_mouse(on);
    ok(event_loop, "view.info", json!({}));
}

#[test]
fn reporting_on_shows_mouse_left_of_the_position() {
    let mut view = viewing(true, 40);
    let row = status(&mut view);
    assert!(row.contains("mouse  1/"), "{row:?}");
    assert!(row.ends_with(" 0%"), "{row:?}");
    assert!(
        !row.contains("mouse off") && !row.contains("no mouse"),
        "{row:?}"
    );
}

#[test]
fn released_shows_mouse_off_and_back_on_shows_mouse() {
    let mut view = viewing(true, 40);
    set_mouse(&mut view, false);
    let off = status(&mut view);
    assert!(off.contains("mouse off  1/"), "{off:?}");
    set_mouse(&mut view, true);
    let on = status(&mut view);
    assert!(
        on.contains("mouse  1/") && !on.contains("mouse off"),
        "{on:?}"
    );
}

#[test]
fn a_terminal_without_mouse_reporting_shows_no_mouse_and_the_state_cannot_change_it() {
    let mut view = viewing(false, 40);
    assert!(status(&mut view).contains("no mouse  1/"));
    set_mouse(&mut view, true);
    let row = status(&mut view);
    assert!(row.contains("no mouse  1/"), "{row:?}");
}

#[test]
fn on_a_narrow_terminal_the_indicator_goes_before_the_position_does() {
    let mut view = viewing(true, 22);
    let row = status(&mut view);
    assert!(!row.contains("mouse"), "{row:?}");
    assert!(row.contains("1/"), "{row:?}");
    assert!(row.starts_with(" story.md"), "{row:?}");
}

#[test]
fn a_message_that_would_be_cut_keeps_its_room_and_the_indicator_goes() {
    let mut view = viewing(true, 40);
    view.view_mut()
        .set_message(Some("a message of length".to_owned()));
    let row = status(&mut view);
    assert!(row.contains("a message of length"), "{row:?}");
    assert!(!row.contains("mouse"), "{row:?}");
    view.view_mut().set_message(Some("short".to_owned()));
    let row = status(&mut view);
    assert!(
        row.contains("short") && row.contains("mouse  1/"),
        "{row:?}"
    );
}

#[test]
fn the_indicator_appears_at_the_width_that_leaves_the_path_its_minimum() {
    let shown = |width: u16| status(&mut viewing(true, width)).contains("mouse");
    // 16 columns for the path, two between, the word, two more and
    // the position `1/5 0%` with its margin.
    assert!(!shown(31));
    assert_eq!(
        status(&mut viewing(true, 32)),
        " story.md         mouse  1/5 0%"
    );
    assert!((32..80).all(shown));
}
