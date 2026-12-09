//! The status line on the virtual client: the last row of the screen,
//! with the path, the cursor's position, the keys pending and the
//! message slot.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps(color: ColorDepth) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(color),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps
}

fn repo_file(name: &str) -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join(name)
        .canonicalize()
        .unwrap()
}

fn temp_file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-status-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    static FILES: AtomicUsize = AtomicUsize::new(0);
    let path = dir.join(format!("{}-{name}", FILES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

/// A viewer of `path` at `width` by `height`, with the path the status
/// line shows set to `shown`: a stable name.
fn viewing_as(path: &Path, shown: &str, width: u16, height: u16, glyphs: Glyphs) -> EventLoop {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size { width, height };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(ColorDepth::Rgb)), size);
    event_loop.open(path.to_str().unwrap(), glyphs).unwrap();
    event_loop.view_mut().set_path(Some(shown.to_owned()));
    event_loop.draw().unwrap();
    event_loop
}

fn viewing(text: &str, width: u16, height: u16) -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = temp_file("doc.md", text);
    (
        viewing_as(&path, "story.md", width, height, Glyphs::Unicode),
        tmp,
    )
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

fn paragraphs(n: usize) -> String {
    (1..=n)
        .map(|i| format!("Paragraph {i}"))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n"
}

fn feed(event_loop: &mut EventLoop, keys: &str) {
    ok(event_loop, "keys.feed", json!({ "keys": keys }));
}

#[test]
fn view_render_returns_every_row_and_the_last_is_the_status_line() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 11);
    let rows = screen(&mut view);
    assert_eq!(rows.len(), 11);
    assert!(rows[0].contains("doc.md"), "the breadcrumbs bar: {rows:?}");
    assert_eq!(rows[1], "Paragraph 1");
    assert_eq!(rows[9], "Paragraph 5");
    assert!(rows[10].contains("story.md"), "{rows:?}");
}

#[test]
fn the_status_line_shows_the_path_and_line_over_total_and_the_percent_of_view_info() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 10);
    ok(&mut view, "view.cursor", json!({"line": 21}));
    let info = ok(&mut view, "view.info", json!({}));
    let percent = info["percent"].as_u64().unwrap();
    assert_eq!(info["cursor"], 21);
    let row = status(&mut view);
    // 59 source lines: line 21 is at 35%.
    assert_eq!(percent, 35);
    // A blank column at each end: the position ends on column 38,
    // the mouse indicator before it.
    assert_eq!(
        row,
        format!(" story.md{}mouse  21/59 {percent}%", " ".repeat(14))
    );
}

#[test]
fn the_percent_of_the_status_line_is_what_goto_percent_goes_back_to() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 10);
    for line in [1, 3, 5, 21, 33, 57, 59] {
        ok(&mut view, "view.cursor", json!({ "line": line }));
        let info = ok(&mut view, "view.info", json!({}));
        let (shown, percent) = (info["cursor"].clone(), info["percent"].clone());
        ok(&mut view, "view.goto", json!({"target": "top"}));
        ok(
            &mut view,
            "view.goto",
            json!({"target": "percent", "value": percent}),
        );
        let back = ok(&mut view, "view.info", json!({}));
        assert_eq!(back["cursor"], shown, "{percent}% from line {shown}");
        assert_eq!(back["percent"], percent);
    }
}

#[test]
fn the_first_line_is_0_percent_and_the_last_100() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 10);
    assert!(status(&mut view).ends_with("1/59 0%"));
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    assert!(status(&mut view).ends_with("59/59 100%"));
}

#[test]
fn typed_keys_are_pending_in_the_status_line_until_the_motion_completes() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 10);
    let idle = status(&mut view);
    feed(&mut view, "4");
    let pending = status(&mut view);
    assert!(pending.starts_with(" story.md  4"), "{pending:?}");
    feed(&mut view, "j");
    let after = status(&mut view);
    assert_eq!(ok(&mut view, "view.info", json!({}))["top"], 2);
    assert_eq!(after.len(), idle.len(), "{after:?} against {idle:?}");
    assert!(after.starts_with(" story.md "), "{after:?}");
    assert!(!after.starts_with(" story.md  4"), "{after:?}");
}

#[test]
fn a_key_prefix_is_pending_too() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 10);
    feed(&mut view, "g");
    assert!(status(&mut view).starts_with(" story.md  g"));
    feed(&mut view, "g");
    assert!(!status(&mut view).starts_with(" story.md  g"));
}

#[test]
fn the_message_area_is_empty_without_a_message_and_shows_the_text_of_one() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 60, 10);
    let empty = status(&mut view);
    assert!(
        empty.starts_with(" story.md") && !empty.contains("saved"),
        "{empty:?}"
    );
    view.view_mut()
        .set_message(Some("saved the bookmark".into()));
    let shown = status(&mut view);
    assert!(
        shown.starts_with(" story.md  saved the bookmark"),
        "{shown:?}"
    );
    view.view_mut().set_message(None);
    assert_eq!(status(&mut view), empty);
}

#[test]
fn a_message_is_sanitised_before_it_reaches_the_terminal() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 60, 10);
    view.view_mut()
        .set_message(Some("bad \u{1b}[31m red \u{202e} \u{9b}31m".into()));
    // Any command draws the frame.
    ok(&mut view, "view.info", json!({}));
    let row = status(&mut view);
    assert!(row.contains("bad \u{fffd}[31m red"), "{row:?}");
    assert!(!row.contains('\u{1b}') && !row.contains('\u{202e}') && !row.contains('\u{9b}'));
    let bytes = &view.front_end().redraws().last().unwrap().bytes;
    assert!(!bytes.windows(5).any(|w| w == b"\x1b[31m"), "{bytes:?}");
}

#[test]
fn a_hostile_path_is_sanitised_too() {
    let (_tmp, path) = temp_file("doc.md", "text\n");
    let mut view = viewing_as(&path, "a\u{1b}]0;x\u{7}b.md", 40, 4, Glyphs::Unicode);
    ok(&mut view, "view.info", json!({}));
    let row = status(&mut view);
    assert!(row.starts_with(" a\u{fffd}]0;x\u{fffd}b.md"), "{row:?}");
}

#[test]
fn a_long_path_loses_its_beginning_and_the_position_stays_whole() {
    let (_tmp, path) = temp_file("doc.md", &paragraphs(30));
    let shown = "some/deeply/nested/directory/of/documents/architecture.md";
    let mut view = viewing_as(&path, shown, 40, 10, Glyphs::Unicode);
    let row = status(&mut view);
    assert_eq!(row.chars().count(), 40 - 1, "{row:?}");
    assert!(row.starts_with(" \u{2026}"), "{row:?}");
    assert!(row.ends_with("mouse  1/59 0%"), "{row:?}");
    let head = row.strip_suffix("mouse  1/59 0%").unwrap().trim();
    let kept = head.trim_start_matches('\u{2026}');
    assert!(shown.ends_with(kept), "{kept:?}");

    let mut view = viewing_as(&path, shown, 40, 10, Glyphs::Ascii);
    let row = status(&mut view);
    assert!(row.starts_with(" ..."), "{row:?}");
    assert!(row.ends_with("1/59 0%"), "{row:?}");
}

#[test]
fn a_pending_key_and_a_message_are_kept_when_the_path_gives_way() {
    let (_tmp, path) = temp_file("doc.md", &paragraphs(30));
    let shown = "some/deeply/nested/directory/of/documents/architecture.md";
    let mut view = viewing_as(&path, shown, 50, 10, Glyphs::Unicode);
    view.view_mut().set_message(Some("oops".into()));
    feed(&mut view, "2");
    let row = status(&mut view);
    assert!(row.contains("  2  oops"), "{row:?}");
    assert!(row.ends_with("1/59 0%"), "{row:?}");
}

#[test]
fn the_row_is_the_status_class_and_the_position_the_position_class() {
    let (view, _tmp) = viewing(&paragraphs(30), 40, 11);
    let path = view.front_end().style_at(2, 10).unwrap();
    assert!(path.reverse && !path.bold, "{path:?}");
    let blank = view.front_end().style_at(20, 10).unwrap();
    assert!(blank.reverse, "the whole row is drawn: {blank:?}");
    let position = view.front_end().style_at(38, 10).unwrap();
    assert!(position.reverse && position.bold, "{position:?}");
    let document = view.front_end().style_at(0, 1).unwrap();
    assert!(!document.reverse);
}

#[test]
fn reverse_survives_a_terminal_without_colour() {
    let (_tmp, path) = temp_file("doc.md", &paragraphs(3));
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 30,
        height: 4,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(ColorDepth::None)), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Ascii)
        .unwrap();
    event_loop.draw().unwrap();
    assert!(event_loop.front_end().style_at(0, 3).unwrap().reverse);
    let bytes = &event_loop.front_end().redraws()[0].bytes;
    assert!(bytes.windows(4).any(|w| w == b"\x1b[7m"), "{bytes:?}");
}

#[test]
fn a_view_without_a_document_has_an_empty_status_line() {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 20,
        height: 3,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(ColorDepth::Rgb)), size);
    event_loop.draw().unwrap();
    assert_eq!(screen(&mut event_loop), ["", "", ""]);
}

#[test]
fn a_screen_of_two_rows_is_only_the_bar_and_the_status_line() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 30, 2);
    assert_eq!(screen(&mut view).len(), 2);
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    assert!(status(&mut view).ends_with("59/59 100%"));
}

#[test]
fn the_status_line_of_the_prompt_fixture_matches_the_snapshot() {
    let mut view = viewing_as(
        &repo_file("prompt.md"),
        "prompt.md",
        80,
        25,
        Glyphs::Unicode,
    );
    ok(&mut view, "view.cursor", json!({"line": 10}));
    feed(&mut view, "1");
    // Without the breadcrumbs bar, which holds the checkout's path.
    insta::assert_snapshot!(screen(&mut view)[1..].join("\n"));
}

#[test]
fn a_typed_key_is_pending_in_the_status_line() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 10);
    view.sender()
        .send(Event::Key(codeless_keymap::parse("2").unwrap()))
        .unwrap();
    view.turn().unwrap();
    assert!(status(&mut view).starts_with(" story.md  2"));
}

fn key(event_loop: &mut EventLoop, notation: &str) {
    event_loop
        .sender()
        .send(Event::Key(codeless_keymap::parse(notation).unwrap()))
        .unwrap();
    event_loop.turn().unwrap();
}

fn bind(event_loop: &mut EventLoop, keys: &str, command: &str) {
    ok(
        event_loop,
        "keys.bind",
        json!({"context": "document", "keys": keys, "command": command}),
    );
}

/// Stands in for `nav.back` with an empty history, which nav provides.
#[test]
fn a_failing_key_command_shows_its_message_and_the_session_goes_on() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 260, 10);
    bind(&mut view, "x", "view.goto target=nowhere");
    assert!(!status(&mut view).contains("target"));
    key(&mut view, "x");
    let row = status(&mut view);
    let message =
        dispatch(&mut view, "view.goto", json!({"target": "nowhere"})).unwrap_err()["message"]
            .as_str()
            .unwrap()
            .to_owned();
    assert!(row.contains(&message), "{row}");
}

#[test]
fn nav_back_with_nothing_to_go_back_to_shows_that() {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut view = EventLoop::new(
        session,
        Client::new_virtual(caps(ColorDepth::Rgb)),
        Size {
            width: 60,
            height: 10,
        },
    );
    let (_tmp, path) = temp_file("doc.md", &paragraphs(30));
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    bind(&mut view, "b", "nav.back");
    key(&mut view, "b");
    assert!(status(&mut view).contains("nothing to go back to"));
}

#[test]
fn a_message_does_not_block_the_next_key() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 60, 10);
    bind(&mut view, "x", "view.goto target=nowhere");
    key(&mut view, "x");
    let before = ok(&mut view, "view.info", json!({}))["cursor"]
        .as_u64()
        .unwrap();
    key(&mut view, "j");
    let after = ok(&mut view, "view.info", json!({}))["cursor"]
        .as_u64()
        .unwrap();
    assert!(after > before);
}

#[test]
fn a_second_message_replaces_the_first() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 80, 10);
    bind(&mut view, "x", "view.goto target=nowhere");
    bind(&mut view, "y", "view.cursor line=9999");
    key(&mut view, "x");
    let first = status(&mut view);
    key(&mut view, "y");
    let second = status(&mut view);
    assert_ne!(first, second);
    let message =
        dispatch(&mut view, "view.goto", json!({"target": "nowhere"})).unwrap_err()["message"]
            .as_str()
            .unwrap()
            .to_owned();
    assert!(!second.contains(&message), "{second}");
}

#[test]
fn a_successful_key_command_clears_the_message() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 60, 10);
    let clean = status(&mut view);
    bind(&mut view, "x", "view.goto target=nowhere");
    key(&mut view, "x");
    assert_ne!(status(&mut view), clean);
    key(&mut view, "j");
    assert!(!status(&mut view).contains("nowhere"));
}

#[test]
fn without_a_message_the_message_area_is_empty() {
    let (mut view, _tmp) = viewing(&paragraphs(30), 40, 10);
    assert_eq!(
        status(&mut view),
        format!(" story.md{}mouse  1/59 0%", " ".repeat(16))
    );
}
