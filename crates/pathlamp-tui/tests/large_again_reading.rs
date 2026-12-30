//! The viewer on a large file that is read again (release 5,
//! large-file-read-again): the old document is on the screen and is read
//! like any other until the new one takes its place by itself, `reading…`
//! stands on the status line meanwhile, and "reloaded" is said then, by the
//! rule that any reload has. The job is held.

mod large_again_common;

use std::sync::atomic::Ordering;

use large_again_common::*;
use pathlamp_core::jobs::State;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// The first screen of the file `name` stays, with its colours and its rows,
/// while the text `new` is parsed; keys are answered in it; then that of
/// `new` is there, without a key.
#[track_caller]
fn stays_and_is_exchanged(name: &str, old: &str, new: &str, drawn: &str) {
    let (_tmp, path) = project(name, old);
    let (mut view, held) = reading_again(&path);
    let before = body(&mut view);
    let (kind, revision) = current(&mut view);
    changes(&mut view, &path, new);
    is_reading(&mut view);
    assert_eq!(body(&mut view), before);
    assert_eq!(current(&mut view), (kind.clone(), revision));

    keys(&mut view, &["j", "space", "G"]);
    assert_ne!(body(&mut view), before, "the keys are answered");
    is_reading(&mut view);
    keys(&mut view, &["1", "G"]);
    assert_eq!(body(&mut view), before);
    is_reading(&mut view);
    assert_eq!(jobs(&mut view, READ).len(), 1);

    release(&mut view, &held);
    has_read(&mut view, true);
    quiet(&mut view);
    assert_eq!(current(&mut view), (kind, json!(2)));
    // At the first line, which is another now.
    keys(&mut view, &["1", "G"]);
    let mut expected = at_once(&path, WIDE, Glyphs::Unicode);
    quiet(&mut expected);
    assert_eq!(body(&mut view), body(&mut expected));
    let screen = rows(&mut view);
    assert!(screen.iter().any(|row| row.contains(drawn)), "{screen:#?}");
}

#[test]
fn a_table_stays_until_the_new_text_is_parsed() {
    let new = csv().replacen('\n', "\n-1,newest,some words,1,x\n", 1);
    stays_and_is_exchanged("big.csv", &csv(), &new, "newest");
}

#[test]
fn markdown_stays_until_the_new_text_is_parsed() {
    let new = format!("# Brand new\n\n{}", markdown());
    stays_and_is_exchanged("big.md", &markdown(), &new, "Brand new");
}

#[test]
fn source_stays_until_the_new_text_is_parsed() {
    let new = format!("fn brand_new() {{}}\n\n{}", source());
    stays_and_is_exchanged("big.rs", &source(), &new, "fn brand_new() {}");
}

/// Shown as rows, and as rows again.
#[test]
fn formatted_json_stays_until_the_new_text_is_parsed() {
    let new = json_text().replacen('[', "[{\"brand\":\"new\"},", 1);
    stays_and_is_exchanged("big.json", &json_text(), &new, "\"brand\": \"new\"");
}

/// In a terminal without the ellipsis, too.
#[test]
fn the_word_is_of_the_glyph_set() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, _held) = parsed(&path, WIDE, Glyphs::Ascii);
    changes(&mut view, &path, &format!("{}last,row\n", csv()));
    let row = status(&mut view);
    assert!(row.contains("reading...  "), "{row:?}");
}

/// The watcher's reload of a file where no line differs is told by nothing
/// but the word while it lasts.
#[test]
fn the_watchers_reload_without_a_changed_line_says_nothing() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = reading_again(&path);
    let before = rows(&mut view);
    watcher_reloads(&mut view, &path);
    is_reading(&mut view);
    release(&mut view, &held);
    assert_eq!(current(&mut view).1, json!(2), "not exchanged");
    assert_eq!(rows(&mut view), before);
}

/// One that somebody waits for is told all the same, and when the new text
/// is there: nothing was reloaded before.
#[test]
fn a_reload_that_was_asked_for_says_reloaded_at_the_exchange() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = reading_again(&path);
    ok(&mut view, "doc.reload", json!({}));
    is_reading(&mut view);
    key(&mut view, "j");
    is_reading(&mut view);
    release(&mut view, &held);
    has_read(&mut view, true);
    key(&mut view, "j");
    has_read(&mut view, false);
}

/// The message has the way in which the place was found, as after any reload.
#[test]
fn the_message_says_how_the_place_was_found() {
    let (_tmp, path) = project("big.rs", &"let same = 1;\n".repeat(20_000));
    let (mut view, held) = reading_again(&path);
    ok(&mut view, "nav.goto", json!({"path": path, "line": 500}));
    changes(&mut view, &path, &"other();\n".repeat(40_000));
    is_reading(&mut view);
    release(&mut view, &held);
    let row = status(&mut view);
    assert!(row.contains("reloaded; place found by line"), "{row:?}");
}

/// The word is there from the opening to the last text, with no gap at the
/// exchange between them; that exchange is no reload.
#[test]
fn a_change_during_the_opening_is_read_after_it() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    let new = csv().replacen('\n', "\n-1,newest,some words,1,x\n", 1);
    changes(&mut view, &path, &new);
    is_reading(&mut view);
    assert_eq!(current(&mut view), (json!("text"), json!(1)));
    held.reading.wait_arrived(1);
    held.reading.open();
    // Each turn that finds the table finds it whole or being read again.
    let mut words = Vec::new();
    while jobs(&mut view, READ).len() < 2 {
        view.turn().unwrap();
        words.push(view_says_reading(&mut view));
    }
    assert!(words.iter().all(|reading| *reading), "{words:?}");
    release(&mut view, &held);
    assert_eq!(current(&mut view), (json!("table"), json!(3)));
    has_read(&mut view, true);
    let screen = rows(&mut view);
    let there = screen.iter().any(|row| row.contains("newest"));
    assert!(there, "{screen:#?}");
}

/// Whether the word is there or the last text is, without a wait between the
/// two questions.
fn view_says_reading(view: &mut EventLoop) -> bool {
    let row = status(view);
    row.contains(WORD) || current(view).1 == json!(3)
}

/// The document shown is another: it says nothing of the file behind it, and
/// the word is there on the way back while the file is read.
#[test]
fn a_file_left_for_another_says_so_only_when_it_is_shown() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = reading_again(&path);
    changes(&mut view, &path, &format!("{}last,row\n", csv()));
    let other = path.with_file_name("other.md");
    ok(&mut view, "doc.open", json!({ "path": other }));
    has_read(&mut view, false);
    ok(&mut view, "nav.back", json!({}));
    is_reading(&mut view);
    ok(&mut view, "nav.forward", json!({}));
    let before = rows(&mut view);
    release(&mut view, &held);
    assert_eq!(rows(&mut view), before);
    ok(&mut view, "nav.back", json!({}));
    has_read(&mut view, false);
    assert_eq!(current(&mut view), (json!("table"), json!(2)));
}

/// What the old document offers it offers still: its headings, and the other
/// view of it, for which nothing is awaited.
#[test]
fn the_old_document_is_no_stand_in_for_the_panes_and_the_other_view() {
    let (_tmp, path) = project("big.md", &markdown());
    let (mut view, _held) = reading_again(&path);
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    let before = body(&mut view);
    let headings = before
        .iter()
        .filter(|row| row.matches("Part 7").count() == 1);
    assert_eq!(headings.count(), 1, "the premise: {before:#?}");
    changes(&mut view, &path, &format!("{}\nlast\n", markdown()));
    is_reading(&mut view);
    assert_eq!(body(&mut view), before);
    ok(&mut view, "pane.close", json!({"name": "toc"}));

    let written = ok(&mut view, "view.format", json!({"enabled": false}));
    assert_eq!(
        written,
        json!({"kind": "markdown", "enabled": false, "formatted": false})
    );
    let screen = body(&mut view);
    let there = screen.iter().any(|row| row.contains("## Part 0"));
    assert!(there, "{screen:#?}");
    let rendered = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(rendered["formatted"], true, "{rendered}");
    is_reading(&mut view);
}

#[test]
fn json_changes_its_view_while_it_is_read_again() {
    let (_tmp, path) = project("big.json", &json_text());
    let (mut view, _held) = reading_again(&path);
    let formatted = body(&mut view);
    changes(&mut view, &path, &format!("{} ", json_text()));
    for enabled in [false, true] {
        let answer = ok(&mut view, "view.format", json!({ "enabled": enabled }));
        assert_eq!(answer["formatted"], enabled, "{answer}");
        assert_eq!(answer.get("reason"), None, "{answer}");
        assert_eq!(body(&mut view) == formatted, enabled);
        is_reading(&mut view);
    }
}

/// What is selected stays while the job is held, and can be moved; it
/// ends at the exchange, as at a reload of a small file.
#[test]
fn a_selection_stays_until_the_exchange_and_ends_as_at_a_reload() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = reading_again(&path);
    keys(&mut view, &["2", "G", "v", "v", "l", "l", "l"]);
    let selected = ok(&mut view, "sel.get", json!({}));
    assert_eq!(selected["text"], "1,nam", "the premise");
    changes(&mut view, &path, &format!("{}last,row\n", csv()));
    is_reading(&mut view);
    assert_eq!(ok(&mut view, "sel.get", json!({})), selected);
    key(&mut view, "l");
    assert_eq!(ok(&mut view, "sel.get", json!({}))["text"], "1,name");
    release(&mut view, &held);

    // A small file has no job.
    let (_tmp, small) = project("small.csv", "0,name0\n1,name1\n2,name2\n");
    let mut at_once = at_once(&small, WIDE, Glyphs::Unicode);
    keys(&mut at_once, &["2", "G", "v", "v", "l", "l", "l", "l"]);
    changes(
        &mut at_once,
        &small,
        "0,name0\n1,name1\n2,name2\nlast,row\n",
    );
    let [ended, expected] = [&mut view, &mut at_once].map(|view| asked(view, "sel.get", json!({})));
    assert_eq!(ended, expected);
    assert_eq!(ended, "sel.none");
}

const FAILURE: &str = "the job's worker panicked";

/// The old document, whose rows are `before`, and nothing awaited.
#[track_caller]
fn waits_no_more(view: &mut EventLoop, before: &[String]) {
    for _ in 0..5 {
        keys(view, &["j", "k"]);
        view.draw().unwrap();
        has_read(view, false);
        assert_eq!(body(view), before);
    }
    assert_eq!(jobs(view, READ).len(), 1, "started again");
    assert_eq!(current(view), (json!("table"), json!(1)));
}

/// The next change is read, whose table has a row more.
#[track_caller]
fn the_next_change_is_read(view: &mut EventLoop, path: &std::path::Path) {
    let new = csv().replacen('\n', "\n-1,newest,some words,1,x\n", 1);
    changes(view, path, &new);
    settle(view, READ);
    has_read(view, true);
    assert_eq!(current(view), (json!("table"), json!(2)));
}

/// Told although the watcher asked for the reload, as the failure of an
/// opening is: the text that is shown is not the file's.
#[test]
fn a_failure_is_told_and_the_old_document_stays() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = reading_again(&path);
    let before = body(&mut view);
    held.broken.store(true, Ordering::SeqCst);
    changes(&mut view, &path, &format!("{}last,row\n", csv()));
    is_reading(&mut view);
    release(&mut view, &held);
    let row = status(&mut view);
    assert!(row.contains(FAILURE), "{row:?}");
    has_read(&mut view, false);
    waits_no_more(&mut view, &before);
    held.broken.store(false, Ordering::SeqCst);
    the_next_change_is_read(&mut view, &path);
}

#[test]
fn a_cancel_is_not_told_and_the_old_document_stays() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, held) = reading_again(&path);
    let before = rows(&mut view);
    changes(&mut view, &path, &format!("{}last,row\n", csv()));
    is_reading(&mut view);
    let (job, state) = jobs(&mut view, READ).remove(0);
    assert_eq!(state, State::Running);
    ok(&mut view, "job.cancel", json!({ "job": job }));
    assert_eq!(rows(&mut view), before, "nothing but the word is gone");
    held.reading.open();
    waits_no_more(&mut view, &before[..before.len() - 1]);
    the_next_change_is_read(&mut view, &path);
}

#[test]
fn the_word_of_following_and_that_of_reading_are_both_there() {
    let (_tmp, path) = project("big.csv", &csv());
    let (mut view, _held) = reading_again(&path);
    ok(&mut view, "user.follow", json!({"state": "start"}));
    changes(&mut view, &path, &format!("{}last,row\n", csv()));
    let row = status(&mut view);
    assert!(row.contains("reading…  follow"), "{row:?}");
}
