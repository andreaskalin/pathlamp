//! A large file that is parsed while a pane has the focus. Beside the
//! contents and the history the parsed document is shown at once; beside the
//! directory pane, whose listing is the current document then, the text is
//! shown until the document has the focus again, and is told and treated as
//! one that is being read (release 5, large-file-parsed-beside-the-loop,
//! R4).

mod large_file_common;

use std::path::Path;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

fn focus(view: &mut EventLoop, pane: &str) {
    ok(view, "pane.open", json!({ "name": pane }));
    ok(view, "pane.focus", json!({ "name": pane }));
}

fn back_to_the_document(view: &mut EventLoop) {
    ok(view, "pane.focus", json!({"name": "document"}));
    ok(view, "pane.close", json!({"name": "dir"}));
    quiet(view);
}

fn says_reading(view: &mut EventLoop) -> bool {
    status(view).contains(WORD)
}

fn format(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["format"].clone()
}

/// A viewer whose file has been parsed behind the focused directory pane.
fn parsed_behind(path: &Path) -> EventLoop {
    let (mut view, held) = held(path, WIDE, Glyphs::Unicode);
    focus(&mut view, "dir");
    assert!(says_reading(&mut view), "the premise");
    release(&mut view, &held);
    let info = ok(&mut view, "doc.info", json!({ "path": path }));
    assert_eq!(info["revision"], 2, "not exchanged");
    view
}

#[test]
fn beside_the_contents_and_the_history_the_parsed_document_is_shown() {
    for pane in ["toc", "history"] {
        let (_tmp, path) = project("big.md", &markdown());
        let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
        focus(&mut view, pane);
        release(&mut view, &held);
        assert!(!says_reading(&mut view), "{pane}");
        let screen = rows(&mut view);
        assert!(!screen.iter().any(|row| row.contains("```")), "{screen:#?}");
        assert_eq!(format(&mut view)["formatted"], true, "{pane}");
    }
}

/// The word is there for as long as the text is.
#[test]
fn the_word_stays_beside_the_directory_pane_until_the_document_is_shown() {
    let (_tmp, path) = project("big.md", &markdown());
    let mut view = parsed_behind(&path);
    keys(&mut view, &["j", "k"]);
    let screen = rows(&mut view);
    assert!(screen.iter().any(|row| row.contains("```")), "{screen:#?}");
    assert!(says_reading(&mut view), "{screen:#?}");
    back_to_the_document(&mut view);
    assert!(!says_reading(&mut view));
    let mut expected = at_once(&path, WIDE, Glyphs::Unicode);
    assert_eq!(rows(&mut view)[1..], rows(&mut expected)[1..]);
}

/// What `=` does while the file is read, with the focus in the document:
/// what it says, and how the parsed document is shown.
fn chosen(path: &Path, times: usize) -> (Value, Value) {
    let (mut view, held) = held(path, WIDE, Glyphs::Unicode);
    keys(&mut view, &vec!["="; times]);
    let said = format(&mut view);
    release(&mut view, &held);
    quiet(&mut view);
    (said, format(&mut view))
}

#[track_caller]
fn is_chosen_beside_the_pane(name: &str, text: &str) {
    let (_tmp, path) = project(name, text);
    for times in 1..=3 {
        let mut view = parsed_behind(&path);
        keys(&mut view, &vec!["="; times]);
        let said = format(&mut view);
        let row = status(&mut view);
        assert!(!row.contains("only one view"), "{name}: {row:?}");
        back_to_the_document(&mut view);
        let shown = format(&mut view);
        assert_eq!((said, shown), chosen(&path, times), "{name}: {times} times");
    }
}

#[test]
fn markdown_is_chosen_for_beside_the_directory_pane() {
    is_chosen_beside_the_pane("big.md", &markdown());
}

#[test]
fn json_is_chosen_for_beside_the_directory_pane() {
    is_chosen_beside_the_pane("big.json", &json_text());
}

/// A job that ends without a document leaves the text as what the file is.
#[test]
fn the_word_goes_beside_the_directory_pane_when_the_job_is_cancelled() {
    let (_tmp, path) = project("big.md", &markdown());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    focus(&mut view, "dir");
    let job = ok(&mut view, "doc.info", json!({ "path": path }))["job"].clone();
    ok(&mut view, "job.cancel", json!({ "job": job }));
    assert!(!says_reading(&mut view));
    held.reading.open();
}
