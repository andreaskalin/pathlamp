//! The reason a file of data is not formatted ("not formatted: invalid
//! JSON ...") leaves the status line when it no longer holds (markdown 6,
//! format-choice-kept): by commands, with no key between that would clear
//! the message line.

mod choice_common;
mod written_common;

use choice_common::*;
use pathlamp_tui::Size;
use serde_json::json;
use written_common::Viewer;

const WIDE: Size = Size {
    width: 140,
    height: 20,
};

const BROKEN: &str = "{\"a\": 1,\n oops}\n";
const MENDED: &str = "{\"a\": 1,\n \"b\": 2}\n";

/// A file that is not valid, asked for formatted, with the reason told.
fn refused() -> Viewer {
    let mut v = viewer_of(Data::Json, BROKEN, WIDE, &[("format.auto", json!("never"))]);
    choose(&mut v, true);
    let status = v.status();
    assert!(status.contains("invalid JSON at 2:"), "{status}");
    v
}

/// Writes `text` to the file and reloads it, shown or not.
fn reload(v: &mut Viewer, text: &str) {
    v.write_file("doc.json", text);
    let doc = v.path("doc.json");
    v.ok("doc.reload", json!({"path": doc}));
}

#[test]
fn the_reason_goes_when_a_reload_makes_the_file_valid() {
    let mut v = refused();
    reload(&mut v, MENDED);
    assert_eq!(v.format(), Data::Json.formatted());
    let status = v.status();
    assert!(!status.contains("not formatted"), "{status}");
}

#[test]
fn the_reason_goes_when_the_file_was_made_valid_behind_the_reader() {
    let mut v = refused();
    let other = v.path("other.md");
    v.ok("doc.open", json!({"path": other}));
    reload(&mut v, MENDED);
    v.ok("nav.back", json!({}));
    assert_eq!(v.format(), Data::Json.formatted());
    let status = v.status();
    assert!(!status.contains("not formatted"), "{status}");
}

/// The reason belongs to the file, not to the one shown after it.
#[test]
fn the_reason_goes_with_the_file_and_is_told_again_with_it() {
    let mut v = refused();
    let other = v.path("other.md");
    v.ok("doc.open", json!({"path": other}));
    let status = v.status();
    assert!(!status.contains("not formatted"), "{status}");
    v.ok("nav.back", json!({}));
    let status = v.status();
    assert!(status.contains("invalid JSON at 2:"), "{status}");
}

/// The directory pane has the focus, and the file is shown beside it.
#[test]
fn the_reason_stays_while_the_file_is_shown_beside_the_directory() {
    let mut v = refused();
    let dir = v.dir.to_str().unwrap().to_owned();
    v.ok("pane.open", json!({"name": "dir"}));
    v.ok("doc.open", json!({"path": dir}));
    let status = v.status();
    assert!(status.contains("invalid JSON at 2:"), "{status}");
}

#[test]
fn another_message_stays() {
    let mut v = refused();
    v.ok("sel.yank", json!({"target": "location"}));
    let told = v.status();
    assert!(told.contains("  copied "), "{told}");
    let other = v.path("other.md");
    v.ok("doc.open", json!({"path": other}));
    assert!(v.status().contains("  copied "), "{}", v.status());
}
