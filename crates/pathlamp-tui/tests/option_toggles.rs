//! `config.toggle name=view.line_numbers` on the virtual client: the
//! command, the numbered gutter of a source document, the status-line
//! message, and the key bound to it in every profile.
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

/// Twelve source lines, so the gutter is two digits wide.
fn code() -> String {
    (1..=12).map(|n| format!("let v{n} = {n};\n")).collect()
}

fn file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-toggles-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

fn viewing_file(name: &str, text: &str) -> (EventLoop, tempfile::TempDir) {
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let size = Size {
        width: 40,
        height: 8,
    };
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), size);
    let (tmp, path) = file(name, text);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn viewing() -> (EventLoop, tempfile::TempDir) {
    viewing_file("main.rs", &code())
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
    let lines = ok(event_loop, "view.render", json!({}));
    serde_json::from_value(lines["lines"].clone()).unwrap()
}

/// The document rows, trailing blanks trimmed.
fn rows(event_loop: &mut EventLoop) -> Vec<String> {
    let all = screen(event_loop);
    all[1..all.len() - 1].to_vec()
}

fn status(event_loop: &mut EventLoop) -> String {
    screen(event_loop).pop().unwrap()
}

fn get(event_loop: &mut EventLoop, name: &str) -> Value {
    ok(event_loop, "config.get", json!({ "name": name }))
}

/// Types `keys` as the terminal client would: one key event each.
fn press(event_loop: &mut EventLoop, keys: &str) {
    for key in keys.split_whitespace() {
        let key = pathlamp_keymap::parse(key).unwrap();
        event_loop.sender().send(Event::Key(key)).unwrap();
        event_loop.turn().unwrap();
    }
}

const NAME: &str = "view.line_numbers";

#[test]
fn toggle_flips_the_option_from_its_default_and_back() {
    let (mut view, _tmp) = viewing();
    assert_eq!(get(&mut view, NAME), json!(false));
    assert_eq!(
        ok(&mut view, "config.toggle", json!({"name": NAME})),
        json!(true)
    );
    assert_eq!(get(&mut view, NAME), json!(true));
    assert_eq!(
        ok(&mut view, "config.toggle", json!({"name": NAME})),
        json!(false)
    );
    assert_eq!(get(&mut view, NAME), json!(false));
}

#[test]
fn an_unknown_option_is_an_error_and_adds_nothing() {
    let (mut view, _tmp) = viewing();
    let before = ok(&mut view, "config.list", json!({}));
    let error = dispatch(
        &mut view,
        "config.toggle",
        json!({"name": "not_a_real_option"}),
    )
    .unwrap_err();
    // The contract (docs/command-signatures.md) says 1001; the story
    // text says -32602.
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(ok(&mut view, "config.list", json!({})), before);
}

#[test]
fn a_source_document_has_a_numbered_gutter_after_the_toggle_and_none_before() {
    let (mut view, _tmp) = viewing();
    assert_eq!(rows(&mut view)[0], "let v1 = 1;");
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    let shown = rows(&mut view);
    assert_eq!(
        shown[..3],
        [" 1 let v1 = 1;", " 2 let v2 = 2;", " 3 let v3 = 3;"]
    );
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    assert_eq!(rows(&mut view)[0], "let v1 = 1;");
}

#[test]
fn the_gutter_is_as_wide_as_the_highest_line_number_and_right_aligned() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    ok(&mut view, "view.goto", json!({"target": "line"}));
    let shown = rows(&mut view);
    assert_eq!(shown[0], " 7 let v7 = 7;");
    assert_eq!(shown[5], "12 let v12 = 12;");
    let (mut short, _tmp) = viewing_file("short.rs", "a\nb\n");
    ok(&mut short, "config.toggle", json!({"name": NAME}));
    assert_eq!(rows(&mut short)[..2], ["1 a", "2 b"]);
}

#[test]
fn a_line_wider_than_the_text_column_is_cut_inside_it_and_scrolls_beside_the_gutter() {
    let long = format!("{}END\nshort\n", "x".repeat(47));
    let (mut view, _tmp) = viewing_file("long.rs", &long);
    // Chopped (`-S`): a wrapping document is release 2 wrap-long-lines'.
    ok(
        &mut view,
        "config.set",
        json!({"name": "view.wrap", "value": false}),
    );
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    let shown = rows(&mut view);
    assert_eq!(shown[0], format!("1 {}", "x".repeat(38)));
    assert_eq!(shown[1], "2 short");
    ok(&mut view, "view.hscroll", json!({"count": 12}));
    let scrolled = rows(&mut view);
    assert_eq!(scrolled[0], format!("1 {}END", "x".repeat(35)));
}

#[test]
fn a_markdown_document_gets_no_gutter() {
    let (mut view, _tmp) = viewing_file("a.md", "# T\n\ntext\n");
    let before = rows(&mut view);
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    assert_eq!(rows(&mut view), before);
}

#[test]
fn the_option_set_before_the_view_opens_applies_to_documents_opened_afterwards() {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session
        .dispatch("config.set", json!({"name": NAME, "value": true}))
        .unwrap();
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let size = Size {
        width: 40,
        height: 8,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    let (_tmp, path) = file("main.rs", &code());
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    assert_eq!(rows(&mut view)[0], " 1 let v1 = 1;");
}

#[test]
fn the_toggle_keys_take_the_same_path_as_the_command() {
    for (profile, keys) in [("less", "- N"), ("vi", "#"), ("emacs", "#")] {
        let (mut view, _tmp) = viewing();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        ok(&mut view, "keys.feed", json!({ "keys": keys }));
        assert_eq!(get(&mut view, NAME), json!(true), "{profile}");
        assert_eq!(rows(&mut view)[0], " 1 let v1 = 1;", "{profile}");
        ok(&mut view, "keys.feed", json!({ "keys": keys }));
        assert_eq!(get(&mut view, NAME), json!(false), "{profile}");
        press(&mut view, keys);
        assert_eq!(get(&mut view, NAME), json!(true), "{profile}, typed");
    }
}

#[test]
fn a_toggle_key_names_the_option_and_its_new_value_in_the_status_line() {
    let (mut view, _tmp) = viewing();
    view.view_mut().set_path(Some("a.rs".into()));
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    press(&mut view, "#");
    let line = status(&mut view);
    assert!(line.contains("view.line_numbers: on"), "{line}");
    assert_eq!(rows(&mut view)[0], " 1 let v1 = 1;");
    press(&mut view, "#");
    let line = status(&mut view);
    assert!(line.contains("view.line_numbers: off"), "{line}");
    assert_eq!(rows(&mut view)[0], "let v1 = 1;");
}

#[test]
fn in_the_less_profile_neither_a_lone_dash_nor_a_lone_n_toggles() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "keys.profile", json!({"name": "less"}));
    ok(&mut view, "keys.feed", json!({"keys": "-"}));
    assert_eq!(get(&mut view, NAME), json!(false));
    ok(&mut view, "keys.feed", json!({"keys": "esc"}));
    ok(&mut view, "keys.feed", json!({"keys": "N"}));
    assert_eq!(get(&mut view, NAME), json!(false));
}
