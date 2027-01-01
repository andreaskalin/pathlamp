//! While a large file is read the viewer starts no job for the text, which
//! would be thrown away; and when the reading ends without a document the
//! text stays, the word goes, and a failure is told once (release 5,
//! large-file-parsed-beside-the-loop).

mod large_file_common;

use std::sync::atomic::Ordering;

use large_file_common::*;
use pathlamp_core::jobs::State;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// What makes something of the text of a document for the view.
const OF_THE_TEXT: [&str; 5] = [
    "doc.highlight",
    "doc.format",
    "doc.data_outline",
    "doc.implicit_links",
    "doc.draw",
];

/// Each of [`OF_THE_TEXT`] with its jobs, those that have any.
fn started(view: &mut EventLoop) -> Vec<(&'static str, usize)> {
    let counted = OF_THE_TEXT.map(|command| (command, jobs(view, command).len()));
    counted
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .collect()
}

/// Moves, draws and commands start none of them; the parsed document has the
/// jobs `then`.
#[track_caller]
fn no_job_for_the_text(name: &str, text: &str, then: &[&str]) {
    let (_tmp, path) = project(name, text);
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    keys(&mut view, &["j", "space", "G", "1", "G"]);
    ok(&mut view, "view.info", json!({}));
    view.draw().unwrap();
    assert_eq!(started(&mut view), [], "for the text of {name}");
    assert_eq!(jobs(&mut view, READ).len(), 1);
    release(&mut view, &held);
    quiet(&mut view);
    let after: Vec<&str> = started(&mut view).iter().map(|(name, _)| *name).collect();
    for job in then {
        assert!(after.contains(job), "no {job} for {name}: {after:?}");
    }
}

#[test]
fn the_text_of_source_is_not_highlighted() {
    no_job_for_the_text("big.rs", &source(), &["doc.highlight"]);
}

#[test]
fn the_text_of_json_is_not_formatted_nor_outlined() {
    no_job_for_the_text(
        "big.json",
        &json_text(),
        &["doc.format", "doc.data_outline"],
    );
}

#[test]
fn no_links_are_looked_for_in_the_text_of_markdown() {
    let text = format!("See other.md.\n\n{}", markdown());
    no_job_for_the_text("big.md", &text, &["doc.implicit_links"]);
}

#[test]
fn nothing_is_made_of_the_text_of_a_table() {
    no_job_for_the_text("big.csv", &csv(), &[]);
}

/// The text is as it was, nothing is awaited and nothing is started again.
#[track_caller]
fn waits_no_more(view: &mut EventLoop) {
    for _ in 0..10 {
        keys(view, &["j", "k"]);
        view.draw().unwrap();
        let screen = rows(view);
        assert!(!screen.last().unwrap().contains("reading"), "{screen:#?}");
        assert!(
            screen
                .iter()
                .any(|row| row.contains("3,name3,some words of 3,")),
            "{screen:#?}"
        );
    }
    assert_eq!(jobs(view, READ).len(), 1, "started again");
    assert_eq!(current(view), (json!("text"), json!(1)));
}

const FAILURE: &str = "the job's worker panicked";

#[test]
fn a_failure_is_told_and_the_text_stays() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    held.broken.store(true, Ordering::SeqCst);
    release(&mut view, &held);
    let row = status(&mut view);
    assert!(row.contains(FAILURE), "{row:?}");
    assert!(!row.contains("reading"), "{row:?}");
    key(&mut view, "j");
    let row = status(&mut view);
    assert!(
        !row.contains(FAILURE),
        "a message lasts until a key: {row:?}"
    );
    key(&mut view, "k");
    waits_no_more(&mut view);
}

/// Also when the reader opened the file by a key, from the viewer.
#[test]
fn a_failure_of_a_file_opened_by_the_command_prompt_is_told() {
    let (_tmp, path) = project("big.csv", &csv());
    let other = path.with_file_name("other.md");
    let (mut view, held) = held(&other, WIDE, Glyphs::Unicode);
    held.broken.store(true, Ordering::SeqCst);
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    let line = format!("nav.goto path={}", path.to_str().unwrap());
    for typed in line.chars() {
        let typed = if typed == ' ' {
            "space".into()
        } else {
            typed.to_string()
        };
        key(&mut view, &typed);
    }
    key(&mut view, "enter");
    assert!(status(&mut view).contains(WORD), "{:?}", status(&mut view));
    release(&mut view, &held);
    let row = status(&mut view);
    assert!(row.contains(FAILURE), "{row:?}");
    assert!(!row.contains("reading"), "{row:?}");
}

#[test]
fn a_cancel_is_not_told_and_the_text_stays() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    let before = status(&mut view);
    assert!(before.contains(WORD), "{before:?}");
    let (job, state) = jobs(&mut view, READ).remove(0);
    assert_eq!(state, State::Running);
    ok(&mut view, "job.cancel", json!({ "job": job }));
    let row = status(&mut view);
    // What is right of the path: how much of the path's beginning is cut
    // depends on where the temporary directory is, and on the word.
    let words = |row: &str| -> Vec<String> {
        let (_path, rest) = row
            .split_once("big.csv")
            .expect("the row has the file's name");
        rest.split_whitespace().map(str::to_owned).collect()
    };
    let mut expected = words(&before);
    expected.retain(|word| word != WORD);
    assert_eq!(words(&row), expected, "nothing but the word is gone");
    held.reading.open();
    waits_no_more(&mut view);
}

/// A new opening, and a reload, read the file again and show it parsed.
#[test]
fn after_a_failure_a_new_opening_and_a_reload_show_the_table() {
    let (_tmp, path) = project("big.csv", &csv());
    let other = path.with_file_name("other.md");
    for reload in [true, false] {
        let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
        held.broken.store(true, Ordering::SeqCst);
        release(&mut view, &held);
        assert!(status(&mut view).contains(FAILURE), "{reload}");
        held.broken.store(false, Ordering::SeqCst);
        if reload {
            ok(&mut view, "doc.reload", json!({}));
        } else {
            ok(&mut view, "doc.open", json!({ "path": other }));
            ok(&mut view, "doc.close", json!({ "path": path }));
            ok(&mut view, "doc.open", json!({ "path": path }));
        }
        settle(&mut view, READ);
        assert_eq!(current(&mut view), (json!("table"), json!(2)), "{reload}");
        let row = status(&mut view);
        assert!(!row.contains("reading"), "{row:?}");
    }
}
