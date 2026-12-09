//! `view.cursor` on the virtual client: the current line, the scroll
//! margin, and how `view.scroll` and `view.goto` move the cursor.
//!
//! The viewer is 40 columns by 10 rows: 9 rows of document and the
//! status line. `paragraphs(30)` lays out as 59 lines: paragraph `i` is
//! layout line `2i - 2` (from 0) and source line `2i - 1`, blank lines
//! between.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const WIDTH: u16 = 40;
const HEIGHT: u16 = 11;
/// The rows of document: the first row is the breadcrumbs bar and the
/// last is the status line.
const DOC: usize = 9;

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

fn temp_file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-cursor-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    static FILES: AtomicUsize = AtomicUsize::new(0);
    let path = dir.join(format!("{}-{name}", FILES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

fn viewing(text: &str) -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = temp_file("doc.md", text);
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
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

fn info(event_loop: &mut EventLoop) -> Value {
    ok(event_loop, "view.info", json!({}))
}

fn top(event_loop: &mut EventLoop) -> u64 {
    info(event_loop)["top"].as_u64().unwrap()
}

/// The cursor's source line, as `view.info` reports it.
fn cursor(event_loop: &mut EventLoop) -> u64 {
    info(event_loop)["cursor"].as_u64().unwrap()
}

fn paragraphs(n: usize) -> String {
    (1..=n)
        .map(|i| format!("Paragraph {i}"))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n"
}

#[test]
fn view_cursor_sets_the_line_and_view_info_reports_it() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    assert_eq!(cursor(&mut view), 1, "the cursor starts on the first line");
    let set = ok(&mut view, "view.cursor", json!({"line": 5}));
    assert_eq!(set["line"], 5);
    assert_eq!(set["index"], 4);
    assert_eq!(cursor(&mut view), 5);
}

#[test]
fn view_cursor_without_a_line_gets_the_cursor() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(&mut view, "view.cursor", json!({"line": 9}));
    let got = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(
        (got["line"].as_u64(), got["index"].as_u64()),
        (Some(9), Some(8))
    );
}

#[test]
fn view_cursor_clamps_a_line_outside_the_document() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    assert_eq!(ok(&mut view, "view.cursor", json!({"line": 0}))["line"], 1);
    assert_eq!(ok(&mut view, "view.cursor", json!({"line": -4}))["line"], 1);
    let last = ok(&mut view, "view.cursor", json!({"line": 100_000}));
    assert_eq!(last["line"], 59);
    assert_eq!(last["index"], 58);
}

#[test]
fn view_cursor_without_a_client_is_1006() {
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    let error = session.dispatch("view.cursor", json!({})).unwrap_err();
    assert_eq!(serde_json::to_value(error).unwrap()["code"], 1006);
}

#[test]
fn the_cursor_is_independent_of_the_top_within_the_viewport() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    // Index 6 is row 6 of 9: the last row the margin allows.
    ok(&mut view, "view.cursor", json!({"line": 7}));
    assert_eq!(top(&mut view), 0, "it is visible: the viewport stays");
}

#[test]
fn a_cursor_past_the_bottom_margin_scrolls_the_viewport() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    // Index 14, margin 2: it must be at most row 6 of 9, so top is 8.
    ok(&mut view, "view.cursor", json!({"line": 15}));
    assert_eq!(top(&mut view), 8);
    assert_eq!(cursor(&mut view), 15);
}

#[test]
fn a_cursor_past_the_top_margin_scrolls_the_viewport_up() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 21}),
    );
    let start = top(&mut view);
    ok(&mut view, "view.cursor", json!({"line": 19}));
    assert!(top(&mut view) < start, "{start}");
    // Index 18 and margin 2: row 2 of the viewport at the least.
    assert_eq!(top(&mut view), 16);
}

#[test]
fn the_margin_is_a_client_option_and_zero_lets_the_cursor_reach_the_edge() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    view.view_mut().set_margin(0);
    ok(&mut view, "view.cursor", json!({"line": 17}));
    // Index 16: the last visible row of 0..=8 needs top 8.
    assert_eq!(top(&mut view), 8);
    ok(&mut view, "view.cursor", json!({"line": 17}));
    assert_eq!(top(&mut view), 8);
    ok(&mut view, "view.cursor", json!({"line": 15}));
    assert_eq!(top(&mut view), 8, "index 14 is on the first row: it stays");
}

#[test]
fn a_margin_too_big_for_the_screen_is_kept_below_half_of_it() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    view.view_mut().set_margin(100);
    ok(&mut view, "view.cursor", json!({"line": 21}));
    // 9 rows: at most 4 lines of margin, so the cursor is in the middle.
    assert_eq!(top(&mut view), 20 - 4);
}

#[test]
fn scrolling_up_with_the_cursor_on_the_top_edge_moves_the_viewport() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    view.view_mut().set_margin(3);
    // A goto puts its target on the first row: the cursor is on the
    // top edge of the viewport.
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 21}),
    );
    assert_eq!(top(&mut view), 20);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -1}),
    );
    assert_eq!(top(&mut view), 19, "the viewport moved");
    let row = ok(&mut view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
        - 19;
    assert_eq!(row, 3, "the cursor is pushed in to the margin");
}

#[test]
fn scrolling_keeps_the_cursor_on_its_screen_row() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    // Index 8 is row 8 of the viewport: beyond the margin, so the
    // viewport was scrolled to top 2 and it is on row 6.
    ok(&mut view, "view.cursor", json!({"line": 9}));
    let start = top(&mut view);
    let index = |v: &mut EventLoop| ok(v, "view.cursor", json!({}))["index"].as_u64().unwrap();
    let row = index(&mut view) - start;
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 3}),
    );
    assert_eq!(top(&mut view), start + 3);
    assert_eq!(index(&mut view), start + 3 + row);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -2}),
    );
    assert_eq!(index(&mut view), start + 1 + row);
}

#[test]
fn scrolling_down_from_the_start_walks_the_cursor_to_the_margin_first() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    let index = |v: &mut EventLoop| ok(v, "view.cursor", json!({}))["index"].as_u64().unwrap();
    for expected in [1, 2] {
        ok(&mut view, "view.scroll", json!({"unit": "line"}));
        assert_eq!((top(&mut view), index(&mut view)), (0, expected));
    }
    ok(&mut view, "view.scroll", json!({"unit": "line"}));
    assert_eq!(
        (top(&mut view), index(&mut view)),
        (1, 3),
        "the view scrolls only on the step after"
    );
}

#[test]
fn scrolling_up_from_the_end_walks_the_cursor_to_the_margin_first() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 100_000}),
    );
    let end = top(&mut view);
    let index = |v: &mut EventLoop| ok(v, "view.cursor", json!({}))["index"].as_u64().unwrap();
    assert_eq!(index(&mut view), 58);
    // The last row is end + 8; the margin allows end + 6, which is 56.
    for expected in [57, 56] {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": -1}),
        );
        assert_eq!((top(&mut view), index(&mut view)), (end, expected));
    }
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -1}),
    );
    assert_eq!((top(&mut view), index(&mut view)), (end - 1, end - 1 + 6));
}

#[test]
fn a_page_scroll_moves_the_cursor_a_page_too() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(&mut view, "view.cursor", json!({"line": 9}));
    let before = ok(&mut view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    let after = ok(&mut view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    assert_eq!(after, before + DOC as u64);
}

#[test]
fn scrolling_at_the_ends_moves_the_cursor_to_the_first_and_last_line() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 100_000}),
    );
    assert_eq!(cursor(&mut view), 59, "the last line");
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -100_000}),
    );
    assert_eq!(top(&mut view), 0);
    assert_eq!(cursor(&mut view), 1, "the first line");
}

#[test]
fn a_document_shorter_than_the_screen_moves_only_the_cursor() {
    let (mut view, _tmp) = viewing(&paragraphs(3));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 2}),
    );
    assert_eq!(top(&mut view), 0);
    assert_eq!(cursor(&mut view), 3, "index 2, the second paragraph");
}

#[test]
fn goto_bottom_makes_the_last_line_current() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    assert_eq!(cursor(&mut view), 59);
    let got = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(got["line"], 59);
    assert_eq!(got["index"], 58);
}

#[test]
fn goto_line_top_and_percent_move_the_cursor_to_the_target() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 21}),
    );
    assert_eq!(cursor(&mut view), 21);
    ok(&mut view, "view.goto", json!({"target": "top"}));
    assert_eq!(cursor(&mut view), 1);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "percent", "value": 50}),
    );
    // Line 30 is a blank line between paragraphs: the blank line.
    assert_eq!(cursor(&mut view), 30);
    ok(&mut view, "view.goto", json!({"target": "line"}));
    assert_eq!(cursor(&mut view), 59, "no value: the last line");
}

#[test]
fn goto_block_moves_from_the_cursor_and_takes_it_along() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(&mut view, "view.cursor", json!({"line": 9}));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "block", "direction": "next"}),
    );
    assert_eq!(cursor(&mut view), 11, "the block after the cursor's");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "block", "direction": "prev", "count": 2}),
    );
    assert_eq!(cursor(&mut view), 7);
}

/// The rows of the document, each with a `B` before it when its first
/// cell is bold and a space when it is not.
fn bold_rows(view: &mut EventLoop) -> Vec<String> {
    let rows: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    rows.iter()
        .skip(1)
        .take(DOC)
        .enumerate()
        .map(|(y, row)| {
            let bold = view
                .front_end()
                .style_at(0, u16::try_from(y + 1).unwrap())
                .is_some_and(|style| style.bold);
            format!("{}|{row}", if bold { 'B' } else { ' ' })
        })
        .collect()
}

#[test]
fn view_render_shows_the_current_line_in_the_cursor_style() {
    let (mut view, _tmp) = viewing(&paragraphs(8));
    ok(&mut view, "view.cursor", json!({"line": 5}));
    insta::assert_snapshot!(bold_rows(&mut view).join("\n"));
}

#[test]
fn the_cursor_line_keeps_the_colours_and_styles_of_its_runs() {
    let (view, _tmp) = viewing("*emph* plain `code`\n");
    let dark = codeless_theme::Theme::builtin("dark").unwrap();
    let emphasis = view.front_end().style_at(0, 1).unwrap();
    assert!(emphasis.italic && emphasis.bold, "{emphasis:?}");
    assert_eq!(emphasis.fg, dark.resolve("emphasis").fg);
    let plain = view.front_end().style_at(5, 1).unwrap();
    assert!(plain.bold && !plain.italic, "{plain:?}");
    let code = view.front_end().style_at(11, 1).unwrap();
    assert!(code.bold);
    assert_eq!(code.fg, dark.resolve("code.inline").fg);
    assert_ne!(code.fg, None);
}

#[test]
fn a_resize_that_shortens_the_document_keeps_the_view_from_showing_past_the_end() {
    let long = (1..=20)
        .map(|i| format!("Paragraph {i} {}", "word ".repeat(10)))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n";
    let (mut view, _tmp) = viewing(&long);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    view.sender()
        .send(Event::Resize(Size {
            width: 120,
            height: HEIGHT,
        }))
        .unwrap();
    view.turn().unwrap();
    let rows: Vec<String> =
        serde_json::from_value(ok(&mut view, "view.render", json!({}))["lines"].clone()).unwrap();
    assert!(
        rows[DOC].starts_with("Paragraph 20"),
        "the last line is on the last row of the document: {rows:?}"
    );
    let index = ok(&mut view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    let top = top(&mut view);
    assert!(
        index >= top && index < top + DOC as u64,
        "{index} in {top}.."
    );
}

#[test]
fn a_resize_that_makes_the_screen_taller_pulls_the_view_back_from_the_end() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    view.sender()
        .send(Event::Resize(Size {
            width: WIDTH,
            height: 21,
        }))
        .unwrap();
    view.turn().unwrap();
    // 19 rows of document: the last position that fills the screen.
    assert_eq!(top(&mut view), 59 - 19);
    let rows: Vec<String> =
        serde_json::from_value(ok(&mut view, "view.render", json!({}))["lines"].clone()).unwrap();
    assert_eq!(rows[19], "Paragraph 30");
    assert_eq!(cursor(&mut view), 59);
}

#[test]
fn in_the_less_profile_n_g_goes_to_line_n_and_g_alone_to_the_first_line() {
    let (mut view, _tmp) = viewing(&paragraphs(30));
    ok(&mut view, "keys.profile", json!({"name": "less"}));
    ok(&mut view, "keys.feed", json!({"keys": "1 5 g"}));
    assert_eq!(cursor(&mut view), 15);
    assert_eq!(top(&mut view), 14);
    ok(&mut view, "keys.feed", json!({"keys": "g"}));
    assert_eq!(cursor(&mut view), 1);
    assert_eq!(top(&mut view), 0);
}

#[test]
fn ctrl_l_is_a_full_redraw_in_every_profile() {
    for profile in ["vi", "emacs", "less"] {
        let (mut view, _tmp) = viewing(&paragraphs(30));
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        let before = view.front_end().redraws().len();
        view.sender()
            .send(Event::Key(codeless_keymap::parse("ctrl-l").unwrap()))
            .unwrap();
        view.turn().unwrap();
        let redraws = view.front_end().redraws();
        assert_eq!(redraws.len(), before + 1, "{profile}");
        assert!(redraws.last().unwrap().full, "{profile}");
    }
}
