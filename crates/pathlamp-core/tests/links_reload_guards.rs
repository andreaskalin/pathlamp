//! What a reload, a close and a cancel do with the detection of implicit
//! links today, and go on doing when a reload while it runs is carried out
//! (release 5, links-after-a-reload-while-looked-for).

mod links_reload_common;

use links_reload_common::*;
use serde_json::json;

#[test]
fn a_reload_when_no_job_runs_is_looked_at_when_asked() {
    let mut script = Script::looking();
    script.gate.open();
    script.run_to_the_end();
    script.reload(NEW);
    assert_eq!(script.ask()["complete"], false);
    script.run_to_the_end();
    assert_complete_with(&script.ask(), &["docs/second.md", "docs/first.md"]);
    assert_eq!(script.jobs().len(), 2);
}

#[test]
fn one_detection_runs_at_a_time_however_often_the_file_is_reloaded() {
    let mut script = Script::looking();
    for text in [NEW, OLD, LAST] {
        script.reload(text);
        assert_eq!(script.ask()["complete"], false);
        assert_eq!(script.running().len(), 1);
    }
}

#[test]
fn a_script_that_asks_again_and_again_gets_the_links_of_the_new_text() {
    let mut script = Script::looking();
    script.reload(NEW);
    assert_eq!(script.ask()["complete"], false);
    script.gate.open();
    let mut asks = 0;
    let result = loop {
        script.run_to_the_end();
        let result = script.ask();
        asks += 1;
        if result["complete"] == true {
            break result;
        }
        assert!(asks < 3, "never complete: {result}");
    };
    assert_complete_with(&result, &["docs/second.md", "docs/first.md"]);
}

#[test]
fn a_document_closed_meanwhile_has_no_job_left_and_none_is_started() {
    let mut script = Script::looking();
    script.reload(NEW);
    script.ask();
    script.call("doc.close", json!({}));
    assert!(script.running().is_empty());
    let jobs = script.jobs().len();
    script.gate.open();
    script.turn();
    assert!(script.running().is_empty());
    assert_eq!(script.jobs().len(), jobs);
    assert_eq!(script.done(), []);
}

#[test]
fn a_detection_the_reader_cancelled_is_not_started_again_by_itself() {
    let mut script = Script::looking();
    let job = script.running()[0]["job"].clone();
    script.call("job.cancel", json!({ "job": job }));
    script.gate.open();
    script.turn();
    assert_eq!(script.jobs().len(), 1);
    assert_eq!(script.ask()["complete"], false);
    assert_eq!(script.jobs().len(), 1, "nor by the next ask");
    assert_eq!(script.done(), []);
}

#[test]
fn a_reload_after_a_cancel_is_looked_at_when_asked() {
    let mut script = Script::looking();
    let job = script.running()[0]["job"].clone();
    script.call("job.cancel", json!({ "job": job }));
    script.reload(NEW);
    assert_eq!(script.ask()["complete"], false);
    script.gate.open();
    script.run_to_the_end();
    assert_complete_with(&script.ask(), &["docs/second.md", "docs/first.md"]);
    assert_eq!(script.jobs().len(), 2);
}

/// Without an extension the text says what the file is.
#[test]
fn a_file_that_is_no_markdown_any_more_is_not_looked_at() {
    let mut script = Script::open("bare", OLD);
    assert_eq!(script.ask()["complete"], false);
    script.gate.wait_arrived(1);
    script.reload(NEW);
    script.ask();
    script.reload("words docs/second.md\n");
    assert_eq!(script.call("doc.info", json!({}))["kind"], "text");
    assert_complete_with(&script.ask(), &[]);
    let jobs = script.jobs().len();
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.jobs().len(), jobs);
    assert_complete_with(&script.ask(), &[]);
}

#[test]
fn with_the_option_turned_off_meanwhile_nothing_more_is_looked_for() {
    let mut script = Script::looking();
    script.reload(NEW);
    script.ask();
    script.call(
        "config.set",
        json!({"name": "nav.implicit_links", "value": false}),
    );
    let jobs = script.jobs().len();
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.jobs().len(), jobs);
    assert_complete_with(&script.ask(), &[]);
}
