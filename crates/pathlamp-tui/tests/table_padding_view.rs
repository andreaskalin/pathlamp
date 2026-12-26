//! A table with a cell much wider than the screen, in the viewer: what is
//! drawn over its padding, scrolled sideways, and what the mouse, the
//! search, the selection and copying find there.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line.

use std::cell::RefCell;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::mouse::{Hit, hit};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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

/// A stand-in for the `clip.copy` of the `pathlamp` crate.
fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| -> Result<Sent, Error> {
            let bytes = params.text.len();
            COPIED.with(|copied| copied.borrow_mut().push(params.text));
            Ok(Sent {
                bytes,
                truncated: false,
            })
        },
    )
}

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing(text: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-table-padding-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("doc.md");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register, stand_in_clip_copy]);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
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
    // A collected job is a turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap();
        }
    }
}

fn scroll_to(view: &mut EventLoop, offset: usize) {
    ok(view, "view.hscroll", json!({"offset": offset}));
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// How the 40 cells of the screen row `y` are drawn: `R` reversed, else `b`
/// bold and `f` in a colour of its own (`B` both), else `.`.
fn styles(view: &mut EventLoop, y: u16) -> String {
    screen(view);
    (0..40)
        .map(|x| {
            let style = view.front_end().style_at(x, y).unwrap();
            match (style.reverse, style.bold, style.fg.is_some()) {
                (true, _, _) => 'R',
                (false, true, true) => 'B',
                (false, true, false) => 'b',
                (false, false, true) => 'f',
                (false, false, false) => '.',
            }
        })
        .collect()
}

/// The first column, frozen, with its bar.
const FROZEN: usize = 8;

/// The width of the centred column.
const WIDE: usize = 239;

fn wide() -> String {
    ["abcdefghi"; 24].join(" ")
}

fn document() -> String {
    format!(
        "| key | {} | n |\n|:--|:-:|--:|\n| alpha | mid | 7 |\n| beta | {}| 12345 |\n| c |  | 1 |\n\n\
         after\n",
        wide(),
        "word ".repeat(20)
    )
}

/// The header, the divider and the three rows, whole.
fn whole_rows() -> Vec<String> {
    let row =
        |k: &str, w: &str, n: &str| -> String { format!(" {k:<5} │ {w:^WIDE$} │ {n:>5} ") };
    let rule = |n| "─".repeat(n);
    vec![
        row("key", &wide(), "n"),
        format!("{}┼{}┼{}", rule(7), rule(WIDE + 2), rule(7)),
        row("alpha", "mid", "7"),
        row("beta", ["word"; 20].join(" ").as_str(), "12345"),
        row("c", "", "1"),
    ]
}

#[test]
fn every_offset_shows_its_part_of_the_padded_rows_beside_the_frozen_column() {
    let (mut view, _tmp) = viewing(&document());
    let rows = whole_rows();
    for offset in [0, 1, 60, 101, 180, 217] {
        scroll_to(&mut view, offset);
        let expected: Vec<String> = rows
            .iter()
            .map(|row| {
                let frozen = row.chars().take(FROZEN);
                let rest = row.chars().skip(FROZEN + offset).take(40 - FROZEN);
                let shown: String = frozen.chain(rest).collect();
                shown.trim_end().to_string()
            })
            .collect();
        assert_eq!(screen(&mut view)[1..6], expected, "offset {offset}");
    }
    assert_eq!(
        screen(&mut view)[3],
        " alpha │                        │     7"
    );
}

#[test]
fn the_end_of_the_scroll_is_the_end_of_the_table() {
    let (mut view, _tmp) = viewing(&document());
    let moved = ok(&mut view, "view.hscroll", json!({"offset": 100_000}));
    assert_eq!(moved["offset"], whole_rows()[0].chars().count() - 40);
}

#[test]
fn padding_is_drawn_as_its_row_and_the_cursor_row_over_it() {
    let (mut view, _tmp) = viewing(&document());
    scroll_to(&mut view, 101);
    let plain = format!("{}f{}", ".".repeat(7), ".".repeat(32));
    // The cursor is on the header: bold to the edge, over the padding too.
    let cursor = format!("{}B{}", "b".repeat(7), "b".repeat(32));
    assert_eq!(styles(&mut view, 1), cursor);
    assert_eq!(styles(&mut view, 2), "f".repeat(40));
    assert_eq!(styles(&mut view, 3), plain);
    ok(&mut view, "view.cursor", json!({"line": 4}));
    scroll_to(&mut view, 101);
    assert_eq!(styles(&mut view, 3), plain);
    assert_eq!(styles(&mut view, 4), cursor);
    assert_eq!(styles(&mut view, 1), plain);
}

#[test]
fn search_marks_stay_on_their_text_beside_the_padding() {
    let (mut view, _tmp) = viewing(&document());
    for key in ["/", "enter"] {
        if key == "enter" {
            ok(
                &mut view,
                "prompt.edit",
                json!({"action": "insert", "text": "mid"}),
            );
        }
        ok(&mut view, "keys.feed", json!({"keys": key}));
    }
    scroll_to(&mut view, 101);
    let row = screen(&mut view)[3].clone();
    let at = row
        .chars()
        .position(|c| c == 'm')
        .expect("the match is shown");
    assert_eq!(at, 26, "{row:?}");
    let marked: Vec<usize> = styles(&mut view, 3)
        .chars()
        .enumerate()
        .filter_map(|(x, style)| (style == 'R').then_some(x))
        .collect();
    assert_eq!(marked, [26, 27, 28]);
}

#[test]
fn a_selection_over_the_padding_copies_the_source() {
    let md = document();
    let (mut view, _tmp) = viewing(&md);
    let start = md.find("alpha").unwrap();
    let end = md.find("12345").unwrap() + "12345".len();
    ok(
        &mut view,
        "sel.set",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    );
    let text = ok(&mut view, "sel.get", json!({}))["text"].clone();
    assert_eq!(text, md[start..end]);
    scroll_to(&mut view, 101);
    let rows = [styles(&mut view, 3), styles(&mut view, 4)];
    // Only the text is reversed, never the padding: `alpha` and `mid`, then
    // `beta` and the words that fill the rest of its row.
    let (dots, marked) = (|n| ".".repeat(n), |n| "R".repeat(n));
    assert_eq!(
        rows,
        [
            format!(".{}.f{}{}{}", marked(5), dots(18), marked(3), dots(11)),
            format!(".{}..f{}", marked(4), marked(32)),
        ]
    );
}

#[test]
fn copying_a_row_copies_its_source_line() {
    let (mut view, _tmp) = viewing(&document());
    ok(&mut view, "view.cursor", json!({"line": 3}));
    scroll_to(&mut view, 101);
    ok(&mut view, "sel.yank", json!({"target": "line"}));
    let copied = COPIED.with(|copied| copied.borrow().clone());
    assert_eq!(copied, ["| alpha | mid | 7 |"]);
}

#[test]
fn a_click_on_padding_finds_no_text_and_takes_the_cursor_to_its_row() {
    let md = document();
    let (mut view, _tmp) = viewing(&md);
    scroll_to(&mut view, 101);
    let offset_at = |view: &mut EventLoop, x, y| match hit(view.view_mut(), x, y) {
        Hit::Document(cell) => cell.and_then(|cell| cell.offset),
        _ => panic!("not the document at {x}, {y}"),
    };
    // Counted from 1: the padding of the first column and of the centred one
    // in the row of `alpha`, and a word of the row of `beta`.
    assert_eq!(offset_at(&mut view, 8, 4), None);
    assert_eq!(offset_at(&mut view, 20, 4), None);
    assert_eq!(
        offset_at(&mut view, 20, 5),
        md.find("word ").map(|at| at + 41)
    );
    ok(&mut view, "view.cursor", json!({"line": 1}));
    scroll_to(&mut view, 101);
    view.sender()
        .send(Event::Mouse(Mouse::Click {
            button: MouseButton::Left,
            col: 15,
            row: 4,
        }))
        .unwrap();
    view.turn().unwrap();
    assert_eq!(ok(&mut view, "view.info", json!({}))["cursor"], 3);
}
