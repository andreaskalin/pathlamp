//! What a reload, a close and a cancel do with the job of a source file's
//! outline today, and go on doing when an ask after a reload replaces the
//! job of the text before (release 5, outline-after-a-reload-while-parsed).

mod outline_reload_common;

use outline_reload_common::*;
use serde_json::json;

#[test]
fn a_reload_when_no_job_runs_is_outlined_when_asked_once() {
    let mut script = Script::looking();
    script.open_and_run_to_the_end();
    assert_eq!(script.upgraded(), [["old_one"]]);
    script.reload(NEW);
    assert_eq!(script.call("doc.outline", json!({}))["complete"], false);
    script.call("sym.outline", json!({}));
    assert_eq!(script.jobs().len(), 2, "one for each revision");
    script.open_and_run_to_the_end();
    assert_eq!(script.upgraded(), [["new_one", "new_two"]]);
    script.assert_outline(&["new_one", "new_two"]);
}

#[test]
fn a_reload_alone_starts_no_job_and_stops_none() {
    let mut script = Script::looking();
    let jobs = script.jobs();
    script.reload(NEW);
    script.reload(LAST);
    assert_eq!(script.jobs(), jobs);
}

/// As a viewer with colour starts one by itself after a reload.
#[test]
fn a_job_of_the_text_there_is_now_goes_on_when_the_outline_is_asked_for() {
    let mut script = Script::looking();
    script.reload(NEW);
    let job = script.session.highlight(None, None).unwrap().job;
    let jobs = script.jobs();
    script.call("doc.outline", json!({}));
    script.call("sym.outline", json!({}));
    assert_eq!(script.jobs(), jobs);
    assert_eq!(script.running(), [job]);
    script.open_and_run_to_the_end();
    script.assert_outline(&["new_one", "new_two"]);
}

#[test]
fn after_a_cancel_and_a_reload_one_ask_is_enough() {
    let mut script = Script::looking();
    script.call("job.cancel", json!({"job": "j1"}));
    script.reload(NEW);
    script.call("doc.outline", json!({}));
    script.open_and_run_to_the_end();
    assert_eq!(script.upgraded(), [["new_one", "new_two"]]);
    script.assert_outline(&["new_one", "new_two"]);
}

#[test]
fn a_document_closed_meanwhile_leaves_no_job_and_no_upgrade() {
    let mut script = Script::looking();
    script.reload(NEW);
    script.call("doc.outline", json!({}));
    script.call("doc.close", json!({}));
    assert!(script.running().is_empty());
    let jobs = script.jobs();
    script.gate.open();
    script.turn();
    assert_eq!(script.jobs(), jobs);
    assert_eq!(script.upgraded(), Vec::<Vec<String>>::new());
}
