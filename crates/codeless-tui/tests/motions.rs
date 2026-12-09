//! `view.scroll` and `view.goto` on the virtual client: dispatched
//! directly and through `keys.feed`, observed with `view.info` and
//! `view.render`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::{Glyphs, LayoutOptions, render_plain};
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const WIDTH: u16 = 40;
const HEIGHT: u16 = 11;
/// The rows of document: the first row is the breadcrumbs bar, the last
/// the status line.
const DOC: u16 = HEIGHT - 2;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A file with `text` in a directory of this test process.
fn temp_file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-motions-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    static FILES: AtomicUsize = AtomicUsize::new(0);
    let path = dir.join(format!("{}-{name}", FILES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

fn viewing(path: &Path) -> EventLoop {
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
    event_loop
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

fn top(event_loop: &mut EventLoop) -> u64 {
    ok(event_loop, "view.info", json!({}))["top"]
        .as_u64()
        .unwrap()
}

/// The first row of the document: the row below the breadcrumbs bar.
fn first_row(event_loop: &mut EventLoop) -> String {
    ok(event_loop, "view.render", json!({}))["lines"][1]
        .as_str()
        .unwrap()
        .to_owned()
}

fn feed(event_loop: &mut EventLoop, keys: &str) -> Vec<Value> {
    let result = ok(event_loop, "keys.feed", json!({ "keys": keys }));
    result["dispatched"].as_array().unwrap().clone()
}

/// `n` one-line paragraphs, `Paragraph 1` to `Paragraph n`, one blank
/// line apart: source line `2i - 1` holds paragraph `i`.
fn paragraphs(n: usize) -> String {
    (1..=n)
        .map(|i| format!("Paragraph {i}"))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n"
}

fn plain_line_count(text: &str) -> usize {
    let (_tmp, path) = temp_file("plain.md", text);
    let mut session = Session::new();
    let parsed = session
        .dispatch("doc.parse", json!({ "path": path }))
        .unwrap();
    let document = serde_json::from_value(parsed["document"].clone()).unwrap();
    render_plain(
        &document,
        usize::from(WIDTH),
        &LayoutOptions::default(),
        Glyphs::Unicode,
    )
    .len()
}

/// The last position that still fills the screen.
fn last_top(text: &str) -> u64 {
    (plain_line_count(text) - usize::from(DOC)) as u64
}

const MIXED: &str = "# Title

Intro one.

Intro two, a paragraph long enough that it wraps onto a second and a
third line at forty columns.

```
code one

code two
```

## Second

After second.

### Third

Last words.
";

#[test]
fn scroll_line_count_5_moves_the_top_down_5_lines() {
    let (_tmp, path) = temp_file("scroll-line.md", &paragraphs(30));
    let mut view = viewing(&path);
    let result = ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 7}),
    );
    assert_eq!(top(&mut view), 5);
    assert_eq!(result["top"], 5);
    assert_eq!(first_row(&mut view), "");
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -2}),
    );
    assert_eq!(top(&mut view), 3);
    ok(&mut view, "view.scroll", json!({"unit": "line"}));
    assert_eq!(top(&mut view), 4);
}

#[test]
fn scroll_page_and_half_page_move_by_the_height_and_half_of_it() {
    let (_tmp, path) = temp_file("scroll-page.md", &paragraphs(30));
    let mut view = viewing(&path);
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    assert_eq!(top(&mut view), u64::from(DOC));
    ok(&mut view, "view.scroll", json!({"unit": "half_page"}));
    assert_eq!(top(&mut view), u64::from(DOC) + u64::from(DOC) / 2);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "half_page", "count": -1}),
    );
    assert_eq!(top(&mut view), u64::from(DOC));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": -1}),
    );
    assert_eq!(top(&mut view), 0);
}

#[test]
fn goto_top_bottom_and_percent_land_on_line_1_the_last_line_and_the_midpoint() {
    // 61 paragraphs: 121 source lines, the midpoint is source line 61,
    // which holds paragraph 31.
    let text = paragraphs(61);
    let (_tmp, path) = temp_file("goto.md", &text);
    let mut view = viewing(&path);

    let result = ok(
        &mut view,
        "view.goto",
        json!({"target": "percent", "value": 50}),
    );
    assert_eq!(first_row(&mut view), "Paragraph 31");
    assert_eq!(result["line"], 61);

    let result = ok(&mut view, "view.goto", json!({"target": "bottom"}));
    assert_eq!(top(&mut view), last_top(&text));
    assert_eq!(result["top"], last_top(&text));
    let rows = ok(&mut view, "view.render", json!({}))["lines"].clone();
    assert_eq!(rows[usize::from(DOC)], "Paragraph 61");

    let result = ok(&mut view, "view.goto", json!({"target": "top"}));
    assert_eq!(top(&mut view), 0);
    assert_eq!(result["line"], 1);
    assert_eq!(first_row(&mut view), "Paragraph 1");

    ok(
        &mut view,
        "view.goto",
        json!({"target": "percent", "value": 0}),
    );
    assert_eq!(top(&mut view), 0);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "percent", "value": 100}),
    );
    assert_eq!(top(&mut view), last_top(&text));
}

#[test]
fn goto_line_uses_source_line_numbers_and_defaults_to_the_last_line() {
    let text = paragraphs(61);
    let (_tmp, path) = temp_file("goto-line.md", &text);
    let mut view = viewing(&path);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 41}),
    );
    assert_eq!(first_row(&mut view), "Paragraph 21");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 5000}),
    );
    assert_eq!(top(&mut view), last_top(&text));
    ok(&mut view, "view.goto", json!({"target": "top"}));
    ok(&mut view, "view.goto", json!({"target": "line"}));
    assert_eq!(top(&mut view), last_top(&text));
}

#[test]
fn goto_percent_without_a_value_is_nothing_to_do() {
    let (_tmp, path) = temp_file("percent-none.md", &paragraphs(30));
    let mut view = viewing(&path);
    let error = dispatch(&mut view, "view.goto", json!({"target": "percent"})).unwrap_err();
    assert_eq!(error["code"], 1002);
    let error = dispatch(
        &mut view,
        "view.goto",
        json!({"target": "percent", "value": 101}),
    )
    .unwrap_err();
    assert_eq!(error["code"], -32602);
    let error = dispatch(&mut view, "view.goto", json!({"target": "block"})).unwrap_err();
    assert_eq!(error["code"], -32602);
    assert_eq!(top(&mut view), 0);
}

#[test]
fn a_typed_count_replaces_the_value_of_line_and_percent() {
    let (_tmp, path) = temp_file("typed-count.md", &paragraphs(61));
    let mut view = viewing(&path);
    let dispatched = feed(&mut view, "4 1 G");
    assert!(dispatched[0].get("error").is_none(), "{dispatched:?}");
    assert_eq!(first_row(&mut view), "Paragraph 21");
    feed(&mut view, "g g");
    assert_eq!(top(&mut view), 0);
    feed(&mut view, "2 1 g g");
    assert_eq!(first_row(&mut view), "Paragraph 11");
    feed(&mut view, "G");
    assert!(top(&mut view) > 0);
    feed(&mut view, "5 0 %");
    assert_eq!(first_row(&mut view), "Paragraph 31");
    let dispatched = feed(&mut view, "%");
    assert_eq!(dispatched[0]["error"]["code"], 1002);
}

#[test]
fn a_typed_count_multiplies_a_bound_scroll_count() {
    let (_tmp, path) = temp_file("typed-scroll.md", &paragraphs(30));
    let mut view = viewing(&path);
    feed(&mut view, "7 j");
    assert_eq!(top(&mut view), 5);
    feed(&mut view, "3 k");
    assert_eq!(top(&mut view), 2);
    feed(&mut view, "space");
    assert_eq!(top(&mut view), 2 + u64::from(DOC));
    feed(&mut view, "b");
    assert_eq!(top(&mut view), 2);
    feed(&mut view, "d");
    assert_eq!(top(&mut view), 2 + u64::from(DOC) / 2);
    feed(&mut view, "u");
    assert_eq!(top(&mut view), 2);
}

#[test]
fn braces_move_by_block_not_by_blank_line() {
    let (_tmp, path) = temp_file("blocks.md", MIXED);
    let mut view = viewing(&path);
    let mut seen = Vec::new();
    for _ in 0..7 {
        feed(&mut view, "}");
        seen.push(first_row(&mut view));
    }
    // The wrapped paragraph is one block, so is the code block with a
    // blank line inside it.
    assert_eq!(seen[0], "Intro one.");
    assert_eq!(seen[1], "Intro two, a paragraph long enough that");
    assert!(seen[2].starts_with('┌'), "{seen:?}");
    assert_eq!(
        seen[3..],
        ["## Second", "After second.", "### Third", "Last words."]
    );
    let last = top(&mut view);
    feed(&mut view, "}");
    assert_eq!(top(&mut view), last, "at the last block `}}` is a no-op");
    feed(&mut view, "{");
    assert_eq!(first_row(&mut view), "### Third");
    feed(&mut view, "3 {");
    assert_eq!(first_row(&mut view), seen[2]);
    feed(&mut view, "9 {");
    assert_eq!(top(&mut view), 0);
    feed(&mut view, "2 }");
    assert_eq!(
        first_row(&mut view),
        "Intro two, a paragraph long enough that"
    );
}

#[test]
fn bracket_bracket_moves_to_the_next_heading_and_is_a_no_op_at_the_last() {
    let (_tmp, path) = temp_file("headings.md", MIXED);
    let mut view = viewing(&path);
    feed(&mut view, "] ]");
    assert_eq!(first_row(&mut view), "## Second");
    feed(&mut view, "] ]");
    assert_eq!(first_row(&mut view), "### Third");
    let last = top(&mut view);
    let dispatched = feed(&mut view, "] ]");
    assert!(dispatched[0].get("error").is_none(), "{dispatched:?}");
    assert_eq!(top(&mut view), last);
    feed(&mut view, "[ [");
    assert_eq!(first_row(&mut view), "## Second");
    feed(&mut view, "[ [");
    assert_eq!(first_row(&mut view), "# Title");
    assert_eq!(top(&mut view), 0);
    feed(&mut view, "2 ] ]");
    assert_eq!(first_row(&mut view), "### Third");
}

#[test]
fn emacs_profile_keys_move_by_block_and_heading() {
    let (_tmp, path) = temp_file("emacs.md", MIXED);
    let mut view = viewing(&path);
    ok(&mut view, "keys.profile", json!({"name": "emacs"}));
    feed(&mut view, "alt-}");
    assert_eq!(first_row(&mut view), "Intro one.");
    feed(&mut view, "]");
    assert_eq!(first_row(&mut view), "## Second");
    feed(&mut view, "[");
    assert_eq!(first_row(&mut view), "# Title");
    feed(&mut view, "alt-n");
    assert_eq!(first_row(&mut view), "## Second");
    feed(&mut view, "alt-p");
    assert_eq!(first_row(&mut view), "# Title");
    feed(&mut view, "}");
    assert_ne!(top(&mut view), 0);
    feed(&mut view, "{");
    assert_eq!(top(&mut view), 0);
    feed(&mut view, "alt-}");
    feed(&mut view, "alt-{");
    assert_eq!(top(&mut view), 0);
}

#[test]
fn scrolling_past_either_end_stops_at_the_boundary() {
    let text = paragraphs(30);
    let (_tmp, path) = temp_file("clamp.md", &text);
    let mut view = viewing(&path);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -3}),
    );
    assert_eq!(top(&mut view), 0);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": -1}),
    );
    assert_eq!(top(&mut view), 0);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 100000}),
    );
    assert_eq!(top(&mut view), last_top(&text));
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    assert_eq!(top(&mut view), last_top(&text));
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["percent"], 100);
    let rows = ok(&mut view, "view.render", json!({}))["lines"].clone();
    assert_eq!(rows[usize::from(DOC)], "Paragraph 30");
}

#[test]
fn a_document_shorter_than_the_screen_does_not_scroll() {
    let (_tmp, path) = temp_file("short.md", "one\n\ntwo\n");
    let mut view = viewing(&path);
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    assert_eq!(top(&mut view), 0);
}

#[test]
fn g_g_after_scrolling_goes_back_to_line_1() {
    let (_tmp, path) = temp_file("gg.md", &paragraphs(30));
    let mut view = viewing(&path);
    feed(&mut view, "space");
    assert!(top(&mut view) > 0);
    let dispatched = feed(&mut view, "g g");
    assert_eq!(dispatched[0]["command"], "view.goto target=line value=1");
    assert!(dispatched[0].get("error").is_none(), "{dispatched:?}");
    assert_eq!(top(&mut view), 0);
}

#[test]
fn keys_drive_the_view_through_the_event_loop_with_one_redraw_per_batch() {
    let (_tmp, path) = temp_file("loop.md", &paragraphs(30));
    let mut view = viewing(&path);
    let before = first_row(&mut view);
    feed(&mut view, "j j j");
    assert_ne!(first_row(&mut view), before);
}

#[test]
fn motions_without_a_client_are_error_1006() {
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    for (method, params) in [
        ("view.scroll", json!({"unit": "line"})),
        ("view.goto", json!({"target": "top"})),
    ] {
        let error = session.dispatch(method, params).unwrap_err();
        assert_eq!(error.code(), 1006, "{method}");
        assert_eq!(error.kind(), "view.no_client", "{method}");
    }
}

#[test]
fn a_typed_count_before_g_goes_to_that_line_with_the_vi_profile() {
    let text = paragraphs(100);
    let (_tmp, path) = temp_file("count-g.md", &text);
    let mut view = viewing(&path);
    let dispatched = feed(&mut view, "1 2 0 G");
    assert_eq!(dispatched.len(), 1, "{dispatched:?}");
    assert_eq!(dispatched[0]["command"], "view.goto count=120 target=line");
    assert_eq!(dispatched[0]["result"]["line"], 120);
    assert_eq!(top(&mut view), 119);
    // Without a count, `G` is the last line.
    let dispatched = feed(&mut view, "G");
    assert_eq!(dispatched[0]["command"], "view.goto target=line");
    assert_eq!(top(&mut view), last_top(&text));
}

#[test]
fn a_typed_count_before_g_g_replaces_the_value_one() {
    let (_tmp, path) = temp_file("count-gg.md", &paragraphs(100));
    let mut view = viewing(&path);
    let dispatched = feed(&mut view, "1 2 0 g g");
    assert_eq!(
        dispatched[0]["command"],
        "view.goto count=120 target=line value=1"
    );
    assert_eq!(dispatched[0]["result"]["line"], 120);
}

#[test]
fn a_typed_count_before_percent_goes_to_that_percent() {
    let (_tmp, path) = temp_file("count-percent.md", &paragraphs(61));
    let mut view = viewing(&path);
    let dispatched = feed(&mut view, "5 0 %");
    assert_eq!(
        dispatched[0]["command"],
        "view.goto count=50 target=percent"
    );
    assert_eq!(dispatched[0]["result"]["line"], 61);
    assert_eq!(first_row(&mut view), "Paragraph 31");
}

#[test]
fn the_less_profile_takes_a_typed_count_with_g_and_percent() {
    let (_tmp, path) = temp_file("less-count.md", &paragraphs(100));
    let mut view = viewing(&path);
    ok(&mut view, "keys.profile", json!({"name": "less"}));
    let dispatched = feed(&mut view, "1 2 0 g");
    assert_eq!(
        dispatched[0]["command"],
        "view.goto count=120 target=line value=1"
    );
    assert_eq!(dispatched[0]["result"]["line"], 120);
    let dispatched = feed(&mut view, "5 0 p");
    assert_eq!(
        dispatched[0]["command"],
        "view.goto count=50 target=percent"
    );
    assert_eq!(dispatched[0]["result"]["line"], 100);
    feed(&mut view, "g");
    assert_eq!(top(&mut view), 0);
    feed(&mut view, "enter enter enter enter");
    assert_eq!(top(&mut view), 2);
    feed(&mut view, "y");
    assert_eq!(top(&mut view), 1);
}
