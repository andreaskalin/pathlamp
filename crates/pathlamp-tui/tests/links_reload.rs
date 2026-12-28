//! A markdown file reloaded in the viewer while the job that looks for its
//! links still works on the text before: the links of the new text are
//! shown when the jobs have ended, with no further command (release 5,
//! links-after-a-reload-while-looked-for).

mod job_gate_common;
mod links_reload_common;

use links_reload_common::*;
use serde_json::{Value, json};

/// The first `doc.links` since the jobs ended has all there is.
fn assert_complete(looking: &mut Looking, links: usize) {
    let result = looking.ok("doc.links", json!({}));
    assert_eq!(result["complete"], true, "{result}");
    let listed: &Vec<Value> = result["links"].as_array().unwrap();
    assert_eq!(listed.len(), links, "{result}");
}

#[test]
fn a_reload_while_the_links_are_looked_for_shows_those_of_the_new_text() {
    let mut looking = Looking::held("notes.md", OLD);
    looking.reload(NEW);
    looking.open_and_settle();
    looking.assert_shows(&["second.md", "first.md"]);
    assert_complete(&mut looking, 2);
}

#[test]
fn after_three_reloads_the_last_text_has_its_links_from_one_more_job() {
    let mut looking = Looking::held("notes.md", OLD);
    for text in [NEW, OLD, LAST] {
        looking.reload(text);
        let jobs = looking.jobs();
        let running = jobs.iter().filter(|job| job["state"] == "running");
        assert_eq!(running.count(), 1, "{jobs:?}");
    }
    looking.open_and_settle();
    looking.assert_shows(&["third.md"]);
    assert_eq!(looking.jobs().len(), 2, "{:?}", looking.jobs());
    assert_complete(&mut looking, 1);
}

/// The screen is the same with or without the fault; that the new text has
/// been looked at is what differs.
#[test]
fn a_reload_to_a_text_with_nothing_to_find_is_looked_at_too() {
    let mut looking = Looking::held("notes.md", OLD);
    looking.reload(NOTHING);
    looking.open_and_settle();
    looking.assert_shows(&[]);
    assert_eq!(looking.jobs().len(), 2, "{:?}", looking.jobs());
    assert_complete(&mut looking, 0);
}

#[test]
fn a_reload_with_the_same_text_shows_its_links() {
    let mut looking = Looking::held("notes.md", OLD);
    looking.reload(OLD);
    looking.open_and_settle();
    looking.assert_shows(&["first.md"]);
    assert_complete(&mut looking, 1);
}

/// Without an extension the text says what the file is.
#[test]
fn a_file_that_is_markdown_again_by_the_last_reload_shows_its_links() {
    let mut looking = Looking::held("bare", OLD);
    looking.reload("words docs/third.md\n");
    looking.reload(NEW);
    assert_eq!(looking.ok("doc.info", json!({}))["kind"], "markdown");
    looking.open_and_settle();
    looking.assert_shows(&["second.md", "first.md"]);
    assert_complete(&mut looking, 2);
}
