//! `format.auto` (code 6, format-auto), on the virtual client through
//! the dispatcher: a data document opens formatted when it is minified,
//! never when it is indented, and the reader's `view.format` wins.
//!
//! The fixtures are in `fixtures/data/` (see `fixtures/MANIFEST.md`).
//! The viewer is 60 columns by 20 rows.

mod mouse_common;

use std::path::{Path, PathBuf};

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/data")
        .join(name)
}

/// A viewer on `path`, the options set before it opens.
fn opened(path: &Path, options: &[(&str, Value)]) -> EventLoop {
    opened_at(path, options, 60)
}

fn opened_at(path: &Path, options: &[(&str, Value)], width: u16) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    for (name, value) in options {
        session
            .dispatch("config.set", json!({"name": name, "value": value}))
            .unwrap();
    }
    let size = Size { width, height: 20 };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn formatted(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["format"]["formatted"].clone()
}

fn status(view: &mut EventLoop) -> String {
    screen(view).last().unwrap().clone()
}

#[test]
fn a_one_line_file_longer_than_the_threshold_opens_formatted() {
    let mut view = opened(&fixture("api-answer.json"), &[]);
    let info = ok(&mut view, "view.info", json!({}))["format"].clone();
    assert_eq!(
        info,
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    assert!(
        screen(&mut view)
            .iter()
            .any(|r| r.contains("\"total\": 3,")),
        "{:?}",
        screen(&mut view)
    );
}

#[test]
fn an_indented_file_opens_as_written() {
    let mut view = opened(&fixture("package-lock.json"), &[]);
    assert_eq!(formatted(&mut view), json!(false));
    let info = ok(&mut view, "view.info", json!({}))["format"].clone();
    assert_eq!(info["enabled"], json!(false));
    assert!(
        screen(&mut view)
            .iter()
            .any(|r| r.contains("\"lockfileVersion\": 3,")),
        "{:?}",
        screen(&mut view)
    );
}

#[test]
fn a_long_line_that_is_a_single_string_opens_as_written() {
    let mut view = opened(&fixture("long-string.json"), &[]);
    assert_eq!(formatted(&mut view), json!(false));
}

#[test]
fn an_indented_file_with_a_long_array_line_opens_formatted() {
    // The rule cannot tell GeoJSON with a coordinate line of 811 bytes
    // from a minified file: the line is long and splits into rows.
    let mut view = opened(&fixture("route.geojson"), &[]);
    assert_eq!(formatted(&mut view), json!(true));
}

#[test]
fn never_opens_the_one_line_file_as_written() {
    let mut view = opened(
        &fixture("api-answer.json"),
        &[("format.auto", json!("never"))],
    );
    assert_eq!(formatted(&mut view), json!(false));
}

#[test]
fn always_opens_the_indented_file_formatted() {
    let mut view = opened(
        &fixture("package-lock.json"),
        &[("format.auto", json!("always"))],
    );
    assert_eq!(formatted(&mut view), json!(true));
}

#[test]
fn a_short_one_line_file_opens_as_written_under_minified() {
    let (_tmp, path) = file("short.json", "{\"a\":1,\"b\":[1,2]}\n");
    let mut view = opened(&path, &[]);
    assert_eq!(formatted(&mut view), json!(false));
}

#[test]
fn the_threshold_is_an_option_and_the_line_must_be_longer() {
    let (_tmp, path) = file("short.json", "{\"a\":1,\"b\":[1,2]}\n");
    let mut view = opened(&path, &[("format.auto_min_line", json!(10))]);
    assert_eq!(formatted(&mut view), json!(true));
    let mut equal = opened(&path, &[("format.auto_min_line", json!(17))]);
    assert_eq!(formatted(&mut equal), json!(false));
}

#[test]
fn json_lines_follow_the_same_rule() {
    for (name, expected) in [
        ("long-log.jsonl", true),
        ("mid-log.jsonl", false),
        ("short-log.jsonl", false),
    ] {
        let mut view = opened(&fixture(name), &[]);
        assert_eq!(formatted(&mut view), json!(expected), "{name}");
    }
}

#[test]
fn turning_formatting_off_holds_across_a_reload() {
    let (_tmp, path) = file(
        "one.json",
        &std::fs::read_to_string(fixture("api-answer.json")).unwrap(),
    );
    let mut view = opened(&path, &[]);
    assert_eq!(formatted(&mut view), json!(true));
    ok(&mut view, "view.format", json!({"enabled": false}));
    assert_eq!(formatted(&mut view), json!(false));
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push('\n');
    std::fs::write(&path, text).unwrap();
    ok(
        &mut view,
        "doc.reload",
        json!({"path": path.to_str().unwrap()}),
    );
    assert_eq!(formatted(&mut view), json!(false));
    let rows = screen(&mut view);
    assert!(rows.iter().any(|r| r.contains("{\"total\":3")), "{rows:?}");
}

#[test]
fn an_invalid_one_line_json_file_opens_as_written_with_the_message() {
    let (_tmp, path) = file("bad.json", &format!("{{\"a\":{} oops}}\n", "1".repeat(300)));
    let mut view = opened_at(&path, &[], 120);
    assert_eq!(formatted(&mut view), json!(false));
    let last = status(&mut view);
    assert!(last.contains("not formatted: invalid JSON at 1:"), "{last}");
    assert!(
        screen(&mut view).iter().any(|r| r.contains("{\"a\":1111")),
        "{:?}",
        screen(&mut view)
    );
}

const BAD_XML: &str = "<a>\n  <b>x</c>\n</a>\n";

#[test]
fn an_invalid_xml_file_opens_as_written_with_the_message() {
    let (_tmp, path) = file("bad.xml", BAD_XML);
    let mut view = opened_at(&path, &[], 120);
    assert_eq!(formatted(&mut view), json!(false));
    let info = ok(&mut view, "view.info", json!({}))["format"].clone();
    assert_eq!(info["kind"], json!("xml"), "{info}");
    assert_eq!(info["enabled"], json!(true), "{info}");
    let last = status(&mut view);
    assert!(last.contains("not formatted: invalid XML at 2:"), "{last}");
    let rows = screen(&mut view);
    assert_eq!(&rows[1..4], ["<a>", "  <b>x</c>", "</a>"], "{rows:?}");
}

#[test]
fn an_invalid_svg_file_opens_as_written_with_the_message() {
    let (_tmp, path) = file("bad.svg", BAD_XML);
    let mut view = opened_at(&path, &[], 120);
    assert_eq!(formatted(&mut view), json!(false));
    let last = status(&mut view);
    assert!(last.contains("not formatted: invalid XML at 2:"), "{last}");
}

#[test]
fn an_invalid_html_file_opens_as_written_without_a_message() {
    let (_tmp, path) = file("page.html", BAD_XML);
    let mut view = opened_at(&path, &[], 120);
    assert_ne!(formatted(&mut view), json!(true));
    let last = status(&mut view);
    assert!(!last.contains("not formatted"), "{last}");
    let rows = screen(&mut view);
    assert!(rows.iter().any(|r| r == "  <b>x</c>"), "{rows:?}");
}

#[test]
fn an_extensionless_file_starting_with_a_tag_opens_without_a_message() {
    let (_tmp, path) = file("notes", BAD_XML);
    let mut view = opened_at(&path, &[], 120);
    assert_eq!(formatted(&mut view), json!(false));
    let last = status(&mut view);
    assert!(!last.contains("not formatted"), "{last}");
}

#[test]
fn a_text_file_that_only_starts_like_json_opens_without_a_message() {
    let (_tmp, path) = file("notes", &format!("{{ not json {}\n", "x".repeat(300)));
    let mut view = opened(&path, &[]);
    assert_eq!(formatted(&mut view), json!(false));
    let last = status(&mut view);
    assert!(!last.contains("not formatted"), "{last}");
}

#[test]
fn a_change_of_the_option_applies_to_the_document_the_reader_has_not_toggled() {
    let mut view = opened(&fixture("package-lock.json"), &[]);
    assert_eq!(formatted(&mut view), json!(false));
    ok(
        &mut view,
        "config.set",
        json!({"name": "format.auto", "value": "always"}),
    );
    assert_eq!(formatted(&mut view), json!(true));
    ok(
        &mut view,
        "config.set",
        json!({"name": "format.auto", "value": "never"}),
    );
    assert_eq!(formatted(&mut view), json!(false));
}

#[test]
fn a_change_of_the_option_leaves_a_document_the_reader_toggled() {
    let mut view = opened(&fixture("package-lock.json"), &[]);
    ok(&mut view, "view.format", json!({"enabled": true}));
    ok(
        &mut view,
        "config.set",
        json!({"name": "format.auto", "value": "never"}),
    );
    assert_eq!(formatted(&mut view), json!(true));
}
