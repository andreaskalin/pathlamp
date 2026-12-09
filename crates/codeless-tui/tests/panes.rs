//! The pane framework: `pane.toggle`, `pane.open`, `pane.close`,
//! `pane.focus`, `pane.list` and `pane.resize`, and what they do to
//! `view.info` and the document's layout. Panes are shown here as
//! generic `toc` panes: what a pane draws is up to its own story.

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

const TEXT: &str = "one two three four five six seven eight nine ten eleven twelve \
thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty\n";

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn temp_file(text: &str) -> (tempfile::TempDir, String) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-panes-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    static FILES: AtomicUsize = AtomicUsize::new(0);
    let path = dir.join(format!("{}.md", FILES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, text).unwrap();
    (tmp, path.to_str().unwrap().to_owned())
}

/// An 80x10 virtual client showing a one-paragraph text file.
fn viewing() -> (EventLoop, tempfile::TempDir) {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 80,
        height: 11,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    let (tmp, path) = temp_file(TEXT);
    event_loop.open(&path, Glyphs::Unicode).unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn try_dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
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
            return result.map_err(|e| serde_json::to_value(e).unwrap());
        }
    }
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    try_dispatch(event_loop, method, params).unwrap()
}

fn list(event_loop: &mut EventLoop) -> Value {
    dispatch(event_loop, "pane.list", json!({}))
}

fn names(list: &Value) -> Vec<&str> {
    list["panes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect()
}

fn doc_cols(event_loop: &mut EventLoop) -> u64 {
    dispatch(event_loop, "view.info", json!({}))["document"]["cols"]
        .as_u64()
        .unwrap()
}

fn screen(event_loop: &mut EventLoop) -> Vec<String> {
    let lines = dispatch(event_loop, "view.render", json!({}))["lines"].clone();
    serde_json::from_value(lines).unwrap()
}

#[test]
fn toggling_a_pane_twice_returns_it_to_closed() {
    let (mut event_loop, _tmp) = viewing();
    assert!(names(&list(&mut event_loop)).is_empty());
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "toc"}));
    let between = list(&mut event_loop);
    assert_eq!(names(&between), ["toc"]);
    assert_eq!(between["focus"], "toc");
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "toc"}));
    let after = list(&mut event_loop);
    assert!(names(&after).is_empty());
    assert_eq!(after["focus"], "document");
}

#[test]
fn toggle_on_an_open_pane_closes_it_focused_or_not() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "toc"}));
    dispatch(&mut event_loop, "pane.focus", json!({"name": "document"}));
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "toc"}));
    let closed = list(&mut event_loop);
    assert!(names(&closed).is_empty());
    assert_eq!(closed["focus"], "document");
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "toc"}));
    assert_eq!(list(&mut event_loop)["focus"], "toc");
}

#[test]
fn open_without_focus_on_an_open_pane_leaves_it_open_and_the_focus_alone() {
    let (mut event_loop, _tmp) = viewing();
    let open = json!({"name": "toc", "focus": false});
    dispatch(&mut event_loop, "pane.open", open.clone());
    dispatch(&mut event_loop, "pane.open", open);
    let after = list(&mut event_loop);
    assert_eq!(names(&after), ["toc"]);
    assert_eq!(after["focus"], "document");
}

#[test]
fn open_without_focus_leaves_the_reported_focus_alone() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(
        &mut event_loop,
        "pane.open",
        json!({"name": "toc", "focus": false}),
    );
    let opened = list(&mut event_loop);
    assert_eq!(names(&opened), ["toc"]);
    assert_eq!(opened["focus"], "document");
    dispatch(&mut event_loop, "pane.open", json!({"name": "dir"}));
    assert_eq!(list(&mut event_loop)["focus"], "dir");
    dispatch(
        &mut event_loop,
        "pane.open",
        json!({"name": "toc", "focus": false}),
    );
    assert_eq!(list(&mut event_loop)["focus"], "dir");
}

#[test]
fn a_pane_opens_32_columns_wide_and_takes_them_from_the_document() {
    let (mut event_loop, _tmp) = viewing();
    assert_eq!(doc_cols(&mut event_loop), 80);
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    assert_eq!(list(&mut event_loop)["panes"][0]["width"], 32);
    let info = dispatch(&mut event_loop, "view.info", json!({}));
    assert_eq!(info["document"], json!({"cols": 48, "rows": 9}));
    assert_eq!(info["size"], json!({"cols": 80, "rows": 11}));
    assert_eq!(
        info["panes"],
        json!([{"name": "toc", "width": 32, "focused": true}])
    );
    dispatch(&mut event_loop, "pane.close", json!({"name": "toc"}));
    assert_eq!(doc_cols(&mut event_loop), 80);
}

#[test]
fn a_pane_is_never_wider_than_40_percent_of_the_terminal() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(
        &mut event_loop,
        "view.resize",
        json!({"width": 60, "height": 11}),
    );
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    assert_eq!(list(&mut event_loop)["panes"][0]["width"], 24);
    dispatch(
        &mut event_loop,
        "view.resize",
        json!({"width": 80, "height": 11}),
    );
    dispatch(
        &mut event_loop,
        "pane.resize",
        json!({"name": "toc", "width": 70}),
    );
    assert_eq!(list(&mut event_loop)["panes"][0]["width"], 32);
}

#[test]
fn the_width_and_the_limit_are_options() {
    let (mut event_loop, _tmp) = viewing();
    event_loop.view_mut().set_pane_options(20, 25);
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    assert_eq!(list(&mut event_loop)["panes"][0]["width"], 20);
    dispatch(
        &mut event_loop,
        "pane.resize",
        json!({"name": "toc", "width": 50}),
    );
    assert_eq!(list(&mut event_loop)["panes"][0]["width"], 20);
}

#[test]
fn resize_changes_the_pane_s_width_and_the_document_s_columns_and_lays_it_out_again() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    let before = doc_cols(&mut event_loop);
    let rows_before = screen(&mut event_loop);
    dispatch(
        &mut event_loop,
        "pane.resize",
        json!({"name": "toc", "width": 30}),
    );
    assert_eq!(list(&mut event_loop)["panes"][0]["width"], 30);
    assert_eq!(doc_cols(&mut event_loop), before + 2);
    // Laid out again: every text row is at most the document's columns
    // wide, to the right of the pane.
    let rows = screen(&mut event_loop);
    assert_ne!(rows, rows_before);
    let cols = usize::try_from(before + 2).unwrap();
    for row in &rows[1..rows.len() - 1] {
        let body: String = row.chars().skip(30).collect();
        assert!(body.chars().count() <= cols, "{row:?}");
    }
    assert!(
        rows[1]
            .chars()
            .skip(30)
            .collect::<String>()
            .starts_with("one two")
    );
    dispatch(
        &mut event_loop,
        "pane.resize",
        json!({"name": "toc", "width": 10}),
    );
    assert_eq!(doc_cols(&mut event_loop), 70);
}

#[test]
fn opening_a_pane_lays_the_document_out_at_the_smaller_width() {
    let (mut event_loop, _tmp) = viewing();
    let rows_of_text = |event_loop: &mut EventLoop, from: usize| {
        screen(event_loop)
            .iter()
            .filter(|r| r.chars().skip(from).any(|c| c != ' ' && c != '│'))
            .count()
    };
    let wide = rows_of_text(&mut event_loop, 0);
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    // The title row holds "toc" in the pane's columns, so count from 32.
    let narrow = rows_of_text(&mut event_loop, 32);
    assert!(
        narrow > wide - 1,
        "{narrow} rows at 48 columns, {wide} at 80"
    );
    assert!(narrow >= 4, "{narrow}");
}

#[test]
fn cycling_with_keys_alternates_between_the_pane_and_the_document() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(
        &mut event_loop,
        "pane.open",
        json!({"name": "toc", "focus": false}),
    );
    for expected in ["toc", "document", "toc"] {
        dispatch(&mut event_loop, "keys.feed", json!({"keys": "ctrl-w w"}));
        assert_eq!(list(&mut event_loop)["focus"], expected);
    }
    dispatch(&mut event_loop, "pane.close", json!({"name": "toc"}));
    dispatch(&mut event_loop, "keys.feed", json!({"keys": "ctrl-w w"}));
    assert_eq!(list(&mut event_loop)["focus"], "document");
}

#[test]
fn focus_next_with_the_document_focused_goes_to_the_pane_and_name_document_returns() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(
        &mut event_loop,
        "pane.open",
        json!({"name": "toc", "focus": false}),
    );
    dispatch(&mut event_loop, "pane.focus", json!({"direction": "next"}));
    assert_eq!(list(&mut event_loop)["focus"], "toc");
    dispatch(&mut event_loop, "pane.focus", json!({"name": "document"}));
    assert_eq!(list(&mut event_loop)["focus"], "document");
}

#[test]
fn cycling_visits_every_open_pane_in_order_both_ways_and_never_a_closed_one() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    dispatch(&mut event_loop, "pane.open", json!({"name": "dir"}));
    dispatch(&mut event_loop, "pane.close", json!({"name": "toc"}));
    dispatch(&mut event_loop, "pane.open", json!({"name": "history"}));
    let mut seen = Vec::new();
    for _ in 0..3 {
        dispatch(&mut event_loop, "pane.focus", json!({"direction": "next"}));
        seen.push(list(&mut event_loop)["focus"].as_str().unwrap().to_owned());
    }
    assert_eq!(seen, ["document", "dir", "history"]);
    dispatch(&mut event_loop, "pane.focus", json!({"direction": "prev"}));
    assert_eq!(list(&mut event_loop)["focus"], "dir");
}

#[test]
fn focus_cycling_with_no_pane_open_stays_on_the_document() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.focus", json!({"direction": "next"}));
    dispatch(&mut event_loop, "pane.focus", json!({"direction": "prev"}));
    assert_eq!(list(&mut event_loop)["focus"], "document");
}

#[test]
fn closing_the_focused_pane_returns_focus_to_the_document() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    dispatch(&mut event_loop, "pane.close", json!({"name": "toc"}));
    assert_eq!(list(&mut event_loop)["focus"], "document");
    // Closing a pane that is not open is not an error.
    dispatch(&mut event_loop, "pane.close", json!({"name": "toc"}));
}

#[test]
fn the_focused_pane_decides_the_key_context() {
    let (mut event_loop, _tmp) = viewing();
    assert_eq!(list(&mut event_loop)["context"], "document");
    for (name, context) in [
        ("toc", "toc"),
        ("dir", "dir"),
        ("history", "results"),
        ("results", "results"),
    ] {
        dispatch(&mut event_loop, "pane.open", json!({"name": name}));
        assert_eq!(list(&mut event_loop)["context"], context, "{name}");
    }
}

#[test]
fn bad_names_and_panes_that_are_not_open_are_invalid_params() {
    let (mut event_loop, _tmp) = viewing();
    for (method, params) in [
        ("pane.toggle", json!({"name": "nope"})),
        ("pane.open", json!({"name": "nope"})),
        ("pane.focus", json!({"name": "toc"})),
        ("pane.focus", json!({})),
        ("pane.resize", json!({"name": "toc", "width": 10})),
    ] {
        let error = try_dispatch(&mut event_loop, method, params).unwrap_err();
        assert_eq!(error["code"], -32602, "{method}: {error}");
    }
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    let error = try_dispatch(
        &mut event_loop,
        "pane.resize",
        json!({"name": "toc", "width": 0}),
    )
    .unwrap_err();
    assert_eq!(error["code"], -32602);
}

#[test]
fn a_pane_is_drawn_with_its_title_and_a_divider_beside_the_document() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    let rows = screen(&mut event_loop);
    assert!(rows[1].starts_with("toc"), "{:?}", rows[1]);
    assert_eq!(rows[1].chars().nth(31), Some('│'));
    assert_eq!(rows[4].chars().nth(31), Some('│'));
    let body: String = rows[1].chars().skip(32).collect();
    assert!(body.starts_with("one two"), "{rows:?}");
}

#[test]
fn the_view_still_scrolls_inside_the_smaller_document_area() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    dispatch(&mut event_loop, "view.goto", json!({"target": "bottom"}));
    assert_eq!(
        dispatch(&mut event_loop, "view.info", json!({}))["document"]["rows"],
        9
    );
}

fn fed(event_loop: &mut EventLoop, keys: &str) -> String {
    let result = dispatch(event_loop, "keys.feed", json!({"keys": keys}));
    result["dispatched"][0]["command"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn keys_resolve_in_the_focused_pane_s_context_and_back_in_the_document_s() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    assert_eq!(fed(&mut event_loop, "f"), "prompt.open kind=filter");
    // The filter prompt takes the keys until it is closed.
    fed(&mut event_loop, "esc");
    dispatch(&mut event_loop, "pane.focus", json!({"name": "document"}));
    assert_eq!(fed(&mut event_loop, "f"), "hints.show");
    dispatch(&mut event_loop, "pane.focus", json!({"direction": "next"}));
    assert_eq!(fed(&mut event_loop, "f"), "prompt.open kind=filter");
    fed(&mut event_loop, "esc");
    dispatch(&mut event_loop, "pane.toggle", json!({"name": "toc"}));
    assert_eq!(fed(&mut event_loop, "f"), "hints.show");
}

#[test]
fn a_key_event_resolves_in_the_focused_pane_s_context() {
    let (mut event_loop, _tmp) = viewing();
    dispatch(
        &mut event_loop,
        "keys.bind",
        json!({"context": "toc", "keys": "x", "command": "pane.close name=toc"}),
    );
    dispatch(&mut event_loop, "pane.open", json!({"name": "toc"}));
    dispatch(&mut event_loop, "pane.focus", json!({"name": "document"}));
    event_loop
        .sender()
        .send(Event::Key(codeless_keymap::parse("x").unwrap()))
        .unwrap();
    event_loop.turn().unwrap();
    assert_eq!(names(&list(&mut event_loop)), ["toc"]);
    dispatch(&mut event_loop, "pane.focus", json!({"name": "toc"}));
    event_loop
        .sender()
        .send(Event::Key(codeless_keymap::parse("x").unwrap()))
        .unwrap();
    event_loop.turn().unwrap();
    assert!(names(&list(&mut event_loop)).is_empty());
}
