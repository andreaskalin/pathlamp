//! A reload that changes one line of JSON in several parts keeps the
//! cursor, the screen, the session and the marks on a record between them
//! (typed-place-after-resize, release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use column_motions_common::*;
use mouse_common::{file, key};
use mouse_select_common::{ok, selecting_path};
use pathlamp_tui::EventLoop;
use reload_while_typing_common::type_keys;
use serde_json::{Value, json};
use tempfile::TempDir;
use typed_place_common::screen;

/// 150 records on one line after the time `time`, the value of each one
/// in `edits` with that after it.
fn records(time: &str, edits: &[(usize, &str)]) -> String {
    let record = |n: usize| {
        let edit = edits.iter().find(|edit| edit.0 == n).map_or("", |e| e.1);
        format!("{{\"id\":{n},\"w\":\"word{n}{edit}\"}}")
    };
    let records: Vec<String> = (1..=150).map(record).collect();
    format!("{{\"at\":\"{time}\",\"rows\":[{}]}}\n", records.join(","))
}

fn offset_of(text: &str, part: &str) -> usize {
    text.find(part).unwrap()
}

/// A viewer of 60 by 14 on `text` saved as `name`, in the cursor mode on
/// `word40`.
fn on_word40(text: &str, name: &str) -> (EventLoop, TempDir) {
    let (tmp, path) = file(name, text);
    let mut view = selecting_path(&path, 60, 14);
    column_on(&mut view);
    place(&mut view, 1, offset_of(text, "word40\"") + 1);
    (view, tmp)
}

/// The file written with `text` and read again; the stage it says.
fn reload(view: &mut EventLoop, text: &str) -> Value {
    let path = ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::write(&path, text).unwrap();
    ok(view, "doc.reload", json!({ "path": path }))["stage"].clone()
}

fn session(view: &mut EventLoop) -> Value {
    ok(view, "session.info", json!({}))["location"]["pos"]["offset"].clone()
}

#[test]
fn the_cursor_and_the_screen_stay_on_a_record_between_two_changed_values() {
    let (mut view, _tmp) = on_word40(&records("10:01", &[]), "a.json");
    let before = screen(&mut view);
    let new = records("10:01", &[(10, "xx"), (60, "yy")]);
    let stage = reload(&mut view, &new);
    let after = screen(&mut view);
    assert_eq!(after.at["offset"], json!(offset_of(&new, "word40\"")));
    assert_eq!((after.top, after.rows), (before.top, before.rows));
    assert_eq!(stage, json!("text"));
}

#[test]
fn the_session_and_a_mark_stay_when_the_time_at_the_start_changes_too() {
    let (mut view, _tmp) = on_word40(&records("10:01", &[]), "a.json");
    ok(&mut view, "mark.set", json!({ "name": "a" }));
    let new = records("10:02:33", &[(10, "xx"), (60, "yy")]);
    reload(&mut view, &new);
    let wanted = json!(offset_of(&new, "word40\""));
    let mark = ok(&mut view, "mark.get", json!({ "name": "a" }))["pos"]["offset"].clone();
    assert_eq!(
        (session(&mut view), mark),
        (wanted.clone(), wanted),
        "(the session, the mark)"
    );
}

#[test]
fn a_search_typed_in_the_text_as_written_does_not_scroll() {
    let old = records("10:01", &[]);
    let (mut view, _tmp) = on_word40(&old, "a.json");
    ok(&mut view, "view.format", json!({ "enabled": false }));
    // From the start, so that word40 comes to the bottom of the screen.
    place(&mut view, 1, 1);
    place(&mut view, 1, offset_of(&old, "word40\"") + 1);
    key(&mut view, "/");
    type_keys(&mut view, "word41");
    let before = screen(&mut view);
    assert_eq!(before.top, 4, "the fixture: the top row");
    let new = records("10:01", &[(10, "xx"), (60, "yy")]);
    reload(&mut view, &new);
    assert_eq!(screen(&mut view).top, before.top, "the top row");
    assert_eq!(session(&mut view), json!(offset_of(&new, "word41\"")));
    key(&mut view, "esc");
    let at = report(&mut view);
    assert_eq!(at["offset"], json!(offset_of(&new, "word40\"")));
}

/// The cursor's own value changes as well, and a text file has no heading
/// to go to.
#[test]
fn the_screen_does_not_move_when_the_text_at_the_cursor_is_gone_too() {
    let (mut view, _tmp) = on_word40(&records("10:01", &[]), "a.txt");
    let before = screen(&mut view);
    reload(
        &mut view,
        &records("10:01", &[(10, "xx"), (40, "zz"), (60, "yy")]),
    );
    let after = screen(&mut view);
    assert_eq!(after.top, before.top, "the top row");
    let index = num(&after.at, "index") as u64;
    assert!(
        (after.top..after.top + 12).contains(&index),
        "the cursor is on the screen: {after:?}"
    );
}
