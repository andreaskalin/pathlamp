//! What is as before large-file-parsed-beside-the-loop (release 5): a
//! viewer on a small file, on a large plain text, or on a large file that
//! the session had parsed before it had a loop says no `reading…`, starts no
//! job for it and has the document from its first screen on.

mod large_file_common;

use std::path::Path;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

#[track_caller]
fn never_read(view: &mut EventLoop, kind: &str) {
    for _ in 0..3 {
        keys(view, &["j", "k"]);
        let row = status(view);
        assert!(!row.contains("reading"), "{row:?}");
        assert!(!row.contains("reloaded"), "{row:?}");
        assert_eq!(jobs(view, READ), []);
        assert_eq!(current(view), (json!(kind), json!(1)));
    }
    let info: Value = ok(view, "doc.info", json!({}));
    assert_eq!(info.get("job"), None);
    assert_ne!(info.get("complete"), Some(&json!(false)));
}

fn held_on(path: &Path) -> EventLoop {
    held(path, WIDE, Glyphs::Unicode).0
}

#[test]
fn a_small_table_is_there_at_once() {
    let small: String = csv().split_inclusive('\n').take(100).collect();
    let (_tmp, path) = project("small.csv", &small);
    never_read(&mut held_on(&path), "table");
}

#[test]
fn a_large_plain_text_is_there_at_once() {
    let (_tmp, path) = project("big.txt", &repeated(|n| format!("plain line {n}\n")));
    never_read(&mut held_on(&path), "text");
}

#[test]
fn a_file_that_was_open_before_the_loop_is_there_at_once() {
    let (_tmp, path) = project("big.csv", &csv());
    never_read(&mut at_once(&path, WIDE, Glyphs::Unicode), "table");
}
