//! Guard (release 2, marks-of-a-chopped-long-line): where `v` begins the
//! column cursor on a line that is not wrapped, with matches on the screen,
//! only off it to either side, and none. It stands on a match that starts
//! on the cursor's source line, not above the top row: the one the session
//! is at, else the first, on the screen sideways or not; without one, on
//! the first character of the cursor's row. The view does not scroll
//! sideways for it.
//!
//! The viewer is 40 columns by 10 rows, eight of them the document's.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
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

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({ "keys": keys }));
}

/// A line of `len` letters `a` with `zz` at each of the columns `at`.
fn line(len: usize, at: &[usize]) -> String {
    let mut line = vec!['a'; len];
    for &col in at {
        line[col - 1..=col].fill('z');
    }
    line.into_iter().chain(['\n']).collect()
}

/// A viewer on `source`, wrapping off, searched for `pattern` from the
/// start.
fn searched(source: &str, pattern: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-chopped-column-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("f.txt");
    std::fs::write(&path, source).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 10,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": false }),
    );
    view.draw().unwrap();
    key(&mut view, "/");
    let params = json!({ "action": "insert", "text": pattern });
    ok(&mut view, "prompt.edit", params);
    key(&mut view, "enter");
    (view, tmp)
}

fn scroll(view: &mut EventLoop, offset: u64) {
    let at = ok(view, "view.hscroll", json!({ "offset": offset }));
    assert_eq!(at["offset"], offset, "the premise");
}

/// The line and column `v` begins the column cursor on, which scrolls
/// nothing; turned off again.
fn begun(view: &mut EventLoop) -> (u64, u64) {
    let shown = |view: &mut EventLoop| {
        let info = ok(view, "view.info", json!({}));
        (info["hscroll"].clone(), info["top"].clone())
    };
    let before = shown(view);
    key(view, "v");
    let at = ok(view, "view.column", json!({ "enabled": true }));
    assert_eq!(shown(view), before, "`v` scrolled");
    key(view, "v");
    (at["line"].as_u64().unwrap(), at["col"].as_u64().unwrap())
}

/// Line 2 has matches on every side of a screen scrolled to column 40
/// (columns 41 to 80), line 3 one to its left only, line 4 one to its right
/// only, line 5 none.
fn lines() -> String {
    [
        "row\n".to_owned(),
        line(200, &[5, 50, 120]),
        line(200, &[5]),
        line(200, &[120]),
        line(200, &[]),
    ]
    .concat()
}

#[test]
fn v_stands_on_the_match_the_session_is_at_on_the_screen_or_not() {
    let (mut view, _tmp) = searched(&lines(), "zz");
    scroll(&mut view, 40);
    assert_eq!(begun(&mut view), (2, 5), "left of the screen");

    let (mut view, _tmp) = searched(&lines(), "zz");
    scroll(&mut view, 40);
    key(&mut view, "n");
    assert_eq!(begun(&mut view), (2, 50), "after a step");
    key(&mut view, "n");
    scroll(&mut view, 40);
    assert_eq!(begun(&mut view), (2, 120), "right of the screen");
}

/// The cursor put at the start of line `line`, from another line, and the
/// screen scrolled to column 40.
fn on_line(number: u64) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = searched(&lines(), "zz");
    ok(&mut view, "view.cursor", json!({ "line": 5 }));
    ok(&mut view, "view.cursor", json!({ "line": number }));
    scroll(&mut view, 40);
    (view, tmp)
}

#[test]
fn v_stands_on_the_first_match_of_the_line_though_another_is_on_the_screen() {
    let (mut view, _tmp) = on_line(2);

    assert_eq!(begun(&mut view), (2, 5));
}

#[test]
fn v_stands_on_a_match_that_is_off_the_screen_on_either_side() {
    let (mut view, _tmp) = on_line(3);
    assert_eq!(begun(&mut view), (3, 5), "to the left");

    let (mut view, _tmp) = on_line(4);
    assert_eq!(begun(&mut view), (4, 120), "to the right");
}

#[test]
fn v_without_a_match_on_the_line_stands_on_its_first_character() {
    // Matches are on the screen, on the lines above.
    let (mut view, _tmp) = on_line(5);
    assert_eq!(begun(&mut view), (5, 1));

    let (mut view, _tmp) = on_line(2);
    ok(&mut view, "search.clear", json!({}));
    assert_eq!(begun(&mut view), (2, 1), "the highlights cleared");
}

#[test]
fn v_stands_on_the_start_of_a_match_that_begins_left_of_the_screen() {
    // The 68 letters between the second and third `zz`, and no others.
    let source = format!("row\n{}", line(150, &[5, 50, 120]));
    let (mut view, _tmp) = searched(&source, "a{68}");
    scroll(&mut view, 60);

    assert_eq!(begun(&mut view), (2, 52));
}

// A line of more than 16 KiB is a row for each 16 KiB: the screen's rows
// are parts of one source line.

const PIECE: u64 = 16 * 1024;

/// A line of `pieces` pieces with `zz` at each of the columns `at`, and
/// lines after it.
fn long(pieces: usize, at: &[u64]) -> String {
    let at: Vec<usize> = at
        .iter()
        .map(|&col| usize::try_from(col).unwrap())
        .collect();
    let pieces = pieces * usize::try_from(PIECE).unwrap();
    format!("{}{}", line(pieces, &at), "x\n".repeat(20))
}

fn marked() -> String {
    long(4, &[101, 2 * PIECE + 7, 3 * PIECE + 9])
}

#[test]
fn v_on_a_lower_row_of_a_long_line_goes_up_to_the_first_match_on_the_screen() {
    let (mut view, _tmp) = searched(&marked(), "zz");
    scroll(&mut view, 40);
    key(&mut view, "j j");

    assert_eq!(begun(&mut view), (1, 101));

    // Without the highlights it is the start of the third row.
    ok(&mut view, "search.clear", json!({}));
    let (mut view, _tmp) = searched(&marked(), "zz");
    scroll(&mut view, 40);
    key(&mut view, "j j");
    ok(&mut view, "search.clear", json!({}));
    assert_eq!(begun(&mut view), (1, 2 * PIECE + 1), "the premise");
}

#[test]
fn v_on_a_long_line_does_not_take_a_match_on_a_row_above_the_screen() {
    let (mut view, _tmp) = searched(&marked(), "zz");
    scroll(&mut view, 40);
    key(&mut view, "j j");
    let at = ok(&mut view, "view.scroll", json!({ "unit": "line" }));
    assert_eq!(
        at["top"], 1,
        "the premise: the first row is above the screen"
    );

    assert_eq!(begun(&mut view), (1, 2 * PIECE + 7));
}

#[test]
fn v_on_a_long_line_stands_on_the_match_stepped_to() {
    let (mut view, _tmp) = searched(&marked(), "zz");
    key(&mut view, "n");

    assert_eq!(begun(&mut view), (1, 2 * PIECE + 7));
}

#[test]
fn v_on_a_long_line_does_not_take_a_match_on_a_row_below_the_screen() {
    let (mut view, _tmp) = searched(&long(10, &[9 * PIECE + 5]), "zz");
    key(&mut view, "g g");
    scroll(&mut view, 40);

    assert_eq!(begun(&mut view), (1, 1));
}
