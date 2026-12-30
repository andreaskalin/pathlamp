//! A selection made while a large file is read has the same text when the
//! parsed document has taken the place of the text, however it was made and
//! whatever the parsed document draws of the cursor's line (release 5,
//! large-file-parsed-beside-the-loop, R2).

mod large_file_common;

use std::path::Path;

use large_file_common::*;
use pathlamp_core::Session;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_layout::Glyphs;
use pathlamp_term::{ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// So narrow that a row of the table is several rows of the screen.
const NARROW: Size = Size {
    width: 60,
    height: 20,
};

type Cell = (u16, u16);

/// A viewer that is told of the mouse, whose `doc.read` jobs are held.
fn with_mouse(path: &Path, size: Size) -> (EventLoop, Held) {
    let held = Held::default();
    held.reading.close();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    unwatched(&mut session);
    session.hold_reading(held.reading.hook());
    session.hold_formatting(held.formatting.hook());
    let line = json!({"name": "format.max_line", "value": 1_048_576});
    session.dispatch("config.set", line).unwrap();
    let overrides = Overrides {
        color: Some(ColorDepth::Rgb),
        synchronized_output: Some(false),
        mouse: Some(true),
        ..Overrides::default()
    };
    let caps = detect(&|_| None, &overrides).caps;
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, held)
}

fn gesture(view: &mut EventLoop, gesture: Mouse) {
    view.sender().send(Event::Mouse(gesture)).unwrap();
    view.turn().unwrap();
}

/// The pointer moves from the press at `from` to `to`, the button held.
fn drags(view: &mut EventLoop, from: Cell, to: Cell) {
    let button = MouseButton::Left;
    gesture(view, Mouse::Motion { button, from, to });
}

/// The button is let go at `to`.
fn lets_go(view: &mut EventLoop, from: Cell, to: Cell) {
    let button = MouseButton::Left;
    gesture(view, Mouse::Drag { button, from, to });
}

fn selected(view: &mut EventLoop) -> Value {
    ok(view, "sel.get", json!({}))
}

fn set(view: &mut EventLoop, (line, col): (usize, usize), (to_line, to_col): (usize, usize)) {
    let range = json!({
        "start": {"line": line, "col": col},
        "end": {"line": to_line, "col": to_col},
    });
    ok(view, "sel.set", json!({ "range": range }));
}

/// The parsed document is there, and data as rows.
#[track_caller]
fn exchange(view: &mut EventLoop, held: &Held) {
    release(view, held);
    quiet(view);
    assert_eq!(current(view).1, json!(2), "not exchanged");
}

/// After `steps` a range that `sel.set` selects, and one that is dragged,
/// is the same in the parsed document.
#[track_caller]
fn a_range_stays(name: &str, text: &str, size: Size, steps: &[&str]) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = with_mouse(&path, size);
    keys(&mut view, steps);
    set(&mut view, (1, 2), (1, 8));
    let before = selected(&mut view);
    exchange(&mut view, &held);
    assert_eq!(selected(&mut view), before, "{name}: sel.set");

    let (mut view, held) = with_mouse(&path, size);
    keys(&mut view, steps);
    drags(&mut view, (4, 4), (9, 6));
    lets_go(&mut view, (4, 4), (9, 6));
    let before = selected(&mut view);
    exchange(&mut view, &held);
    assert_eq!(selected(&mut view), before, "{name}: a drag");
}

#[test]
fn a_range_stays_with_the_cursor_on_a_heading() {
    a_range_stays("big.md", &markdown(), WIDE, &[]);
}

#[test]
fn a_range_stays_with_the_cursor_on_a_coloured_line() {
    a_range_stays("big.log", &coloured(), WIDE, &[]);
}

#[test]
fn a_range_stays_with_the_cursor_within_a_wrapped_row() {
    a_range_stays("big.csv", &csv(), NARROW, &["j"]);
}

#[test]
fn a_range_stays_with_the_cursor_within_the_one_line_of_json() {
    a_range_stays("big.json", &json_text(), WIDE, &["j", "j"]);
}

#[test]
fn a_range_stays_in_source() {
    a_range_stays("big.rs", &source(), WIDE, &["j"]);
}

/// The end that a motion has taken along stays where that put it, and the
/// next motion takes it along again.
#[track_caller]
fn a_motion_counts(name: &str, text: &str) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = with_mouse(&path, WIDE);
    set(&mut view, (1, 1), (1, 4));
    let first = selected(&mut view);
    keys(&mut view, &["j", "j", "j", "j"]);
    let before = selected(&mut view);
    assert_ne!(before, first, "{name}: no motion");
    exchange(&mut view, &held);
    assert_eq!(selected(&mut view), before, "{name}");
    keys(&mut view, &["j", "j", "j"]);
    let after = selected(&mut view)["range"]["end"]["line"].as_u64();
    let line = before["range"]["end"]["line"].as_u64();
    assert!(after > line, "{name}: {line:?}, then {after:?}");
}

#[test]
fn a_motion_before_the_exchange_counts_in_markdown() {
    a_motion_counts("big.md", &markdown());
}

#[test]
fn a_motion_before_the_exchange_counts_in_coloured_output() {
    a_motion_counts("big.log", &coloured());
}

/// The button is held over the exchange: the range still begins at the
/// character pressed, though that is in another cell now, and goes to the
/// character under the pointer.
#[track_caller]
fn a_drag_goes_on(name: &str, text: &str, press: Cell, to: Cell) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = with_mouse(&path, WIDE);
    drags(&mut view, press, (press.0 + 3, press.1));
    let before = selected(&mut view);
    exchange(&mut view, &held);
    assert_eq!(selected(&mut view), before, "{name}: at the exchange");
    drags(&mut view, press, to);
    let start = |selected: &Value| selected["range"]["start"].clone();
    let end = |selected: &Value| selected["range"]["end"]["offset"].as_u64();
    let during = selected(&mut view);
    assert_eq!(start(&during), start(&before), "{name}: {during}");
    assert!(end(&during) > end(&before), "{name}: {during}");
    lets_go(&mut view, press, to);
    assert_eq!(selected(&mut view), during, "{name}: let go");

    // The next drag is one of the parsed document.
    drags(&mut view, press, to);
    let next = selected(&mut view);
    let mut parsed = viewer_of_the_parsed(&path);
    drags(&mut parsed, press, to);
    assert_eq!(next, selected(&mut parsed), "{name}: the next drag");
}

fn viewer_of_the_parsed(path: &Path) -> EventLoop {
    let (mut view, held) = with_mouse(path, WIDE);
    exchange(&mut view, &held);
    view
}

#[test]
fn a_drag_goes_on_in_markdown() {
    a_drag_goes_on("big.md", &markdown(), (4, 4), (12, 12));
}

#[test]
fn a_drag_goes_on_in_a_table() {
    a_drag_goes_on("big.csv", &csv(), (4, 4), (12, 12));
}

#[test]
fn a_drag_goes_on_in_coloured_output() {
    a_drag_goes_on("big.log", &coloured(), (12, 4), (14, 12));
}

/// Esc ends the selection and not the drag: a motion after the exchange
/// selects from the character pressed, as one before it does.
#[test]
fn a_drag_goes_on_when_its_selection_was_cleared_before_the_exchange() {
    let (_tmp, path) = project("big.md", &markdown());
    let (mut view, held) = with_mouse(&path, WIDE);
    // The parsed document draws no `*`: another character is there then.
    let press = cell_of(&mut view, "part* 0");
    drags(&mut view, press, (press.0 + 2, press.1));
    let before = selected(&mut view);
    key(&mut view, "esc");
    let none = view.session_mut().dispatch("sel.get", json!({}));
    assert!(none.is_err(), "the premise: {none:?}");
    exchange(&mut view, &held);
    drags(&mut view, press, (12, 12));
    let during = selected(&mut view);
    let start = |selected: &Value| selected["range"]["start"].clone();
    assert_eq!(start(&during), start(&before), "{during}");
}

/// Upwards: the character pressed is the last of the range.
#[test]
fn a_drag_upwards_goes_on_in_markdown() {
    let (_tmp, path) = project("big.md", &markdown());
    let (mut view, held) = with_mouse(&path, WIDE);
    let press = (6, 14);
    drags(&mut view, press, (3, 14));
    let before = selected(&mut view);
    exchange(&mut view, &held);
    drags(&mut view, press, (3, 3));
    let during = selected(&mut view);
    assert_eq!(during["range"]["end"], before["range"]["end"], "{during}");
    let start = |selected: &Value| selected["range"]["start"]["offset"].as_u64();
    assert!(start(&during) < start(&before), "{during}");
}

/// The cell where `needle` begins on the screen, by characters: the rows
/// are those within the screen's frame.
#[track_caller]
fn cell_of(view: &mut EventLoop, needle: &str) -> Cell {
    let rows = rows(view);
    let found = rows.iter().enumerate().find_map(|(y, row)| {
        let at = row.find(needle)?;
        Some((row[..at].chars().count(), y))
    });
    let (x, y) = found.unwrap_or_else(|| panic!("no {needle:?}: {rows:#?}"));
    (u16::try_from(x + 1).unwrap(), u16::try_from(y + 1).unwrap())
}

/// The button is held over the exchange and let go on the last character of
/// `shown`, which the parsed document draws for what ends in `written`: the
/// range takes all of that.
#[track_caller]
fn a_drag_held_ends_whole(name: &str, text: &str, pressed: &str, shown: &str, written: &str) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = with_mouse(&path, WIDE);
    let press = cell_of(&mut view, pressed);
    drags(&mut view, press, (press.0 + 1, press.1));
    exchange(&mut view, &held);
    let (x, y) = cell_of(&mut view, shown);
    let to = (x + u16::try_from(shown.chars().count() - 1).unwrap(), y);
    drags(&mut view, press, to);
    lets_go(&mut view, press, to);
    let selected = selected(&mut view);
    let got = selected["text"].as_str().unwrap();
    assert!(
        got.starts_with(pressed) && got.ends_with(written),
        "{got:?}"
    );
}

#[test]
fn a_drag_held_that_ends_on_a_doubled_quote_takes_both() {
    let text = format!("k,said\n1,\"say \"\"hi\"\"\"\n{}", csv());
    a_drag_held_ends_whole("big.csv", &text, "said", "say \"hi\"", "hi\"\"");
}

#[test]
fn a_drag_held_that_ends_on_an_entity_takes_all_of_it() {
    let text = format!("# Top\n\nfish &amp; chips\n\n{}", markdown());
    a_drag_held_ends_whole("big.md", &text, "Top", "fish &", "fish &amp;");
}

/// By lines a row of the screen is selected, which is part of a line that is
/// wrapped: the same part in the table, whose rows are others, until a motion
/// selects by those.
#[test]
fn a_row_selected_in_a_wrapped_line_stays_in_the_table() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = with_mouse(&path, WIDE);
    key(&mut view, "V");
    let before = selected(&mut view);
    let text = before["text"].as_str().unwrap();
    assert!(csv().starts_with(text) && !text.ends_with('\n'), "{text:?}");
    exchange(&mut view, &held);
    assert_eq!(selected(&mut view), before);
    keys(&mut view, &["j", "j", "j"]);
    let mut parsed = viewer_of_the_parsed(&path);
    keys(&mut parsed, &["V", "j", "j", "j"]);
    assert_eq!(selected(&mut view), selected(&mut parsed));
}
