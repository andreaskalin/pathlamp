//! What the viewer shows of implicit links after a reload, a close, going
//! elsewhere and a cancel today, and goes on showing when the file is also
//! looked at again after a reload while its job runs (release 5,
//! links-after-a-reload-while-looked-for).

mod job_gate_common;
mod links_reload_common;

use links_reload_common::*;
use serde_json::json;

#[test]
fn a_reload_when_no_job_runs_shows_the_links_of_the_new_text() {
    let mut looking = Looking::held("notes.md", OLD);
    looking.open_and_settle();
    looking.assert_shows(&["first.md"]);
    looking.reload(NEW);
    looking.settle();
    looking.assert_shows(&["second.md", "first.md"]);
}

/// Without an extension the text says what the file is.
#[test]
fn a_file_that_is_no_markdown_any_more_gets_no_links_and_no_job() {
    let mut looking = Looking::held("bare", OLD);
    looking.reload("words docs/second.md\n");
    assert_eq!(looking.ok("doc.info", json!({}))["kind"], "text");
    looking.open_and_settle();
    looking.assert_shows(&[]);
    assert_eq!(looking.jobs().len(), 1);
}

#[test]
fn another_document_opened_meanwhile_shows_its_own_links() {
    let mut looking = Looking::held("notes.md", OLD);
    looking.reload(NEW);
    let away = looking.away();
    looking.ok("doc.open", json!({ "path": away }));
    looking.open_and_settle();
    let shown = looking.shown();
    assert!(shown.rows.iter().any(|row| row.contains("Away:")));
    assert_eq!(shown.targets.len(), 1, "{shown:#?}");
    assert!(shown.targets[0].contains("third.md"));
    looking.ok("nav.back", json!({}));
    looking.settle();
    looking.assert_shows(&["second.md", "first.md"]);
}

#[test]
fn a_document_closed_meanwhile_leaves_no_job_and_nothing_of_it_on_the_screen() {
    let mut looking = Looking::held("notes.md", OLD);
    looking.reload(NEW);
    looking.ok("doc.close", json!({}));
    let jobs = looking.jobs();
    assert!(jobs.iter().all(|job| job["state"] != "running"), "{jobs:?}");
    looking.open_and_settle();
    assert_eq!(looking.jobs().len(), jobs.len());
    let shown = looking.shown();
    assert_eq!(shown.targets, Vec::<String>::new());
    assert!(!shown.rows.iter().any(|row| row.contains("docs/")));
}

#[test]
fn a_detection_the_reader_cancelled_is_not_started_again_by_the_viewer() {
    let mut looking = Looking::held("notes.md", OLD);
    let job = looking.jobs()[0]["job"].clone();
    looking.ok("job.cancel", json!({ "job": job }));
    looking.open_and_settle();
    assert_eq!(looking.jobs().len(), 1);
    assert_eq!(looking.shown().targets, Vec::<String>::new());
}

#[test]
fn a_reload_after_a_cancel_shows_the_links_of_the_new_text() {
    let mut looking = Looking::held("notes.md", OLD);
    let job = looking.jobs()[0]["job"].clone();
    looking.ok("job.cancel", json!({ "job": job }));
    looking.reload(NEW);
    looking.open_and_settle();
    looking.assert_shows(&["second.md", "first.md"]);
}
