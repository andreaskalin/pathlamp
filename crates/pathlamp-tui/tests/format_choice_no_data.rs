//! The choice kept for a file that is data by its text alone (markdown 6,
//! format-choice-kept): it holds while the file is no data, as when a
//! program that writes it anew has emptied it, and is shown when it is
//! data again.

mod choice_common;
mod written_common;

use choice_common::*;
use serde_json::{Value, json};
use written_common::{SIZE, Viewer, viewer_with};

const TEXT: &str = "{\"a\": 1, \"b\": 2}\n";

/// Writes `text` to the file, which has no extension, and reloads it.
fn reload(v: &mut Viewer, text: &str) {
    v.write_file("notes", text);
    let doc = v.path("notes");
    v.ok("doc.reload", json!({"path": doc}));
}

fn chosen() -> Viewer {
    let files = [("notes", TEXT), ("other.md", "# Other\n")];
    let mut v = viewer_with(&files, SIZE, &[("format.auto", json!("never"))]);
    choose(&mut v, true);
    assert!(formatted(&mut v));
    v
}

fn formatted(v: &mut Viewer) -> bool {
    v.format()["formatted"] == json!(true)
}

#[test]
fn a_file_emptied_and_written_again_while_shown_is_formatted() {
    let mut v = chosen();
    reload(&mut v, "");
    assert_eq!(v.format(), Value::Null);
    reload(&mut v, TEXT);
    assert!(formatted(&mut v), "{:?}", v.format());
}

#[test]
fn a_file_that_was_empty_when_one_came_back_is_formatted_when_written_again() {
    let mut v = chosen();
    let other = v.path("other.md");
    v.ok("doc.open", json!({"path": other}));
    reload(&mut v, "");
    v.ok("nav.back", json!({}));
    assert_eq!(v.format(), Value::Null);
    assert!(!v.status().contains("formatted"), "{}", v.status());
    reload(&mut v, TEXT);
    assert!(formatted(&mut v), "{:?}", v.format());
}
