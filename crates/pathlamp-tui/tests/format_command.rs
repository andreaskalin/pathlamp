//! `view.format` (code 6, view-format-command), on the virtual client
//! through the dispatcher: it turns the formatted layout of a JSON
//! document on and off, keeps the reader on the place they were at,
//! says why a document is not formatted, and shows `formatted` in the
//! status line while the rows are shown. What it does with a markdown
//! document is in `written_command.rs`.
//!
//! The viewer is 60 columns by 20 rows: the breadcrumbs bar, 18 rows of
//! document and the status line.

mod mouse_common;

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

const W: u16 = 60;
const H: u16 = 20;

/// A one-line JSON array of 120 objects, `{"id":N,"label":"item N"}`.
fn minified() -> String {
    let items: Vec<String> = (0..120)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    format!("[{}]\n", items.join(","))
}

fn viewing_json(name: &str, text: &str) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = viewing_file(
        name,
        text,
        Size {
            width: W,
            height: H,
        },
        false,
    );
    never_auto(&mut view);
    (view, tmp)
}

/// These tests start from a document as written: `format.auto` has its
/// own tests (`format_auto.rs`).
fn never_auto(view: &mut EventLoop) {
    ok(
        view,
        "config.set",
        json!({"name": "format.auto", "value": "never"}),
    );
}

/// The screen's rows, trailing blanks off.
fn rows(view: &mut EventLoop) -> Vec<String> {
    screen(view)
}

fn status(view: &mut EventLoop) -> String {
    rows(view).last().unwrap().clone()
}

fn info_format(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["format"].clone()
}

/// The character column (from 1) of the first `needle` in the one line.
fn col_of(text: &str, needle: &str) -> usize {
    text.find(needle).unwrap() + 1
}

fn shows(view: &mut EventLoop, row: &str) -> bool {
    rows(view).iter().any(|shown| shown.contains(row))
}

#[test]
fn view_format_flips_and_sets_whether_the_document_shows_as_rows() {
    let (mut view, _tmp) = viewing_json("data.json", &minified());
    assert!(!shows(&mut view, "\"label\": \"item 0\""));
    let on = ok(&mut view, "view.format", json!({}));
    assert_eq!(
        on,
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    let shown = rows(&mut view);
    assert!(shown.iter().any(|r| r.trim() == "{"), "{shown:?}");
    assert!(shows(&mut view, "\"id\": 0,"), "{shown:?}");
    assert!(shows(&mut view, "\"label\": \"item 0\""), "{shown:?}");
    let off = ok(&mut view, "view.format", json!({}));
    assert_eq!(
        off,
        json!({"kind": "json", "enabled": false, "formatted": false})
    );
    assert!(shows(&mut view, "[{\"id\":0,\"label\":\"item 0\""));
    let set = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(set["formatted"], json!(true));
    let again = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(again["enabled"], json!(true), "set, not flipped: {again}");
    let unset = ok(&mut view, "view.format", json!({"enabled": false}));
    assert_eq!(unset["enabled"], json!(false));
}

#[test]
fn a_json_lines_file_is_kind_jsonl() {
    let (mut view, _tmp) = viewing_json("log.jsonl", "{\"a\":1}\n{\"b\":2}\n");
    let on = ok(&mut view, "view.format", json!({}));
    assert_eq!(on["kind"], json!("jsonl"), "{on}");
    assert_eq!(on["formatted"], json!(true));
}

#[test]
fn the_view_stays_on_the_place_it_showed_when_formatting_is_turned_on_and_off() {
    let text = minified();
    let (mut view, _tmp) = viewing_json("data.json", &text);
    let col = col_of(&text, "\"label\":\"item 90\"");
    let placed = ok(&mut view, "view.cursor", json!({"line": 1, "col": col}));
    let offset = placed["offset"].clone();
    assert_eq!(offset, json!(col - 1));
    ok(&mut view, "view.format", json!({"enabled": true}));
    assert!(
        shows(&mut view, "\"label\": \"item 90\""),
        "{:?}",
        rows(&mut view)
    );
    assert_eq!(ok(&mut view, "view.cursor", json!({}))["offset"], offset);
    ok(&mut view, "view.format", json!({"enabled": false}));
    let flat: String = rows(&mut view)[1..usize::from(H) - 1].concat();
    assert!(flat.contains("item 90"), "{flat}");
    assert_eq!(ok(&mut view, "view.cursor", json!({}))["offset"], offset);
}

#[test]
fn view_info_reports_format_for_json_and_none_for_text() {
    let (mut view, _tmp) = viewing_json("data.json", &minified());
    assert_eq!(
        info_format(&mut view),
        json!({"kind": "json", "enabled": false, "formatted": false})
    );
    ok(&mut view, "view.format", json!({}));
    assert_eq!(
        info_format(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    let (mut text, _tmp) = viewing_file(
        "notes.txt",
        "Title\n\ntext\n",
        Size {
            width: W,
            height: H,
        },
        false,
    );
    let info = ok(&mut text, "view.info", json!({}));
    assert!(info.get("format").is_none(), "{info}");
}

#[test]
fn invalid_json_answers_not_formatted_and_names_the_line_and_column() {
    let text = "{\n  \"a\": 1,\n  oops\n}\n";
    let (mut view, _tmp) = viewing_file(
        "bad.json",
        text,
        Size {
            width: 200,
            height: H,
        },
        false,
    );
    never_auto(&mut view);
    let answer = ok(&mut view, "view.format", json!({}));
    assert_eq!(answer["kind"], json!("json"));
    assert_eq!(answer["formatted"], json!(false), "{answer}");
    assert_eq!(answer["reason"], json!("invalid"), "{answer}");
    let shown = rows(&mut view);
    assert_eq!(shown[1], "{", "{shown:?}");
    assert_eq!(shown[2], "  \"a\": 1,", "{shown:?}");
    assert_eq!(shown[3], "  oops", "{shown:?}");
    let last = status(&mut view);
    assert!(last.contains("not formatted: invalid JSON at 3:"), "{last}");
    assert_eq!(
        info_format(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": false, "reason": "invalid"})
    );
    let flipped = ok(&mut view, "view.format", json!({}));
    assert_eq!(flipped["enabled"], json!(false), "{flipped}");
    assert!(flipped.get("reason").is_none(), "{flipped}");
}

#[test]
fn a_document_with_one_view_is_error_1002_and_no_client_is_1006() {
    let (mut text, _tmp) = viewing_file(
        "notes.txt",
        "Title\n\ntext\n",
        Size {
            width: W,
            height: H,
        },
        false,
    );
    let error = dispatch(&mut text, "view.format", json!({})).unwrap_err();
    assert_eq!(error["code"], json!(1002), "{error}");
    assert!(
        error["message"].as_str().unwrap().contains("only one view"),
        "{error}"
    );
    let (mut code, _tmp) = viewing_file(
        "main.rs",
        "fn main() {}\n",
        Size {
            width: W,
            height: H,
        },
        false,
    );
    let error = dispatch(&mut code, "view.format", json!({})).unwrap_err();
    assert_eq!(error["code"], json!(1002), "{error}");
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let error = session.dispatch("view.format", json!({})).unwrap_err();
    assert_eq!(error.kind(), "view.no_client");
}

#[test]
fn the_choice_holds_across_a_reload_and_when_another_document_is_shown() {
    let (mut view, tmp) = viewing_json("data.json", &minified());
    let path = tmp.path().join("data.json");
    ok(&mut view, "view.format", json!({"enabled": true}));
    std::fs::write(&path, "{\"changed\":[1,2,3],\"more\":true}\n").unwrap();
    ok(&mut view, "doc.reload", json!({}));
    assert!(shows(&mut view, "\"changed\": ["), "{:?}", rows(&mut view));
    assert_eq!(
        info_format(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    let other = tmp.path().join("other.json");
    std::fs::write(&other, "{\"x\":1}\n").unwrap();
    ok(&mut view, "doc.open", json!({"path": other}));
    assert_eq!(info_format(&mut view)["enabled"], json!(false));
    assert!(shows(&mut view, "{\"x\":1}"), "{:?}", rows(&mut view));
    ok(&mut view, "doc.open", json!({"path": path}));
    assert_eq!(
        info_format(&mut view),
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    assert!(shows(&mut view, "\"changed\": ["), "{:?}", rows(&mut view));
}

#[test]
fn the_status_line_says_formatted_while_the_rows_are_shown() {
    let (mut view, _tmp) = viewing_json("data.json", &minified());
    assert!(!status(&mut view).contains("formatted"));
    ok(&mut view, "view.format", json!({"enabled": true}));
    assert!(
        status(&mut view).contains("formatted"),
        "{}",
        status(&mut view)
    );
    ok(&mut view, "view.format", json!({"enabled": false}));
    assert!(!status(&mut view).contains("formatted"));
}

#[test]
fn a_search_match_and_view_cursor_land_on_the_row_that_shows_the_offset() {
    let text = minified();
    let (mut view, _tmp) = viewing_json("data.json", &text);
    ok(&mut view, "view.format", json!({"enabled": true}));
    ok(&mut view, "search.start", json!({"pattern": "item 77\""}));
    assert!(
        shows(&mut view, "\"label\": \"item 77\""),
        "{:?}",
        rows(&mut view)
    );
    let col = col_of(&text, "\"label\":\"item 101\"");
    ok(&mut view, "view.cursor", json!({"line": 1, "col": col}));
    assert!(
        shows(&mut view, "\"label\": \"item 101\""),
        "{:?}",
        rows(&mut view)
    );
}
