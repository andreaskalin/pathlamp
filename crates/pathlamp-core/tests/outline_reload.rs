//! A source file reloaded while the job that extracts its outline still
//! works on the text before: the outline asked meanwhile comes for the new
//! text, so a script need ask only once (release 5,
//! outline-after-a-reload-while-parsed).

mod outline_reload_common;

use outline_reload_common::*;
use serde_json::json;

const NEW_NAMES: [&str; 2] = ["new_one", "new_two"];

/// `command` asked once after a reload: `sym.upgraded` comes for the new
/// text, and none for the old, and the outline is there.
fn asked_once(command: &str) {
    let mut script = Script::looking();
    script.reload(NEW);
    assert_eq!(script.call(command, json!({}))["complete"], false);
    script.open_and_run_to_the_end();
    assert_eq!(script.upgraded(), [NEW_NAMES]);
    script.assert_outline(&NEW_NAMES);
}

#[test]
fn doc_outline_asked_once_after_a_reload_comes_for_the_new_text() {
    asked_once("doc.outline");
}

#[test]
fn sym_outline_asked_once_after_a_reload_comes_for_the_new_text() {
    asked_once("sym.outline");
}

#[test]
fn after_three_reloads_in_a_row_the_outline_of_the_last_text_comes() {
    let mut script = Script::looking();
    for (text, command) in [
        (NEW, "doc.outline"),
        (OLD, "sym.outline"),
        (LAST, "doc.outline"),
    ] {
        script.reload(text);
        assert_eq!(script.call(command, json!({}))["complete"], false);
        assert_eq!(script.running().len(), 1, "{:?}", script.jobs());
    }
    script.open_and_run_to_the_end();
    assert_eq!(script.upgraded(), [["last_one"]]);
    script.assert_outline(&["last_one"]);
}

#[test]
fn after_a_reload_of_the_same_text_the_outline_comes() {
    let mut script = Script::looking();
    script.reload(OLD);
    assert_eq!(script.call("doc.outline", json!({}))["complete"], false);
    script.open_and_run_to_the_end();
    script.assert_outline(&["old_one"]);
}

/// What a script waits for that waits for jobs, as `job.wait` does.
#[test]
fn waiting_for_the_jobs_that_run_is_enough() {
    let mut script = Script::looking();
    script.reload(NEW);
    assert_eq!(script.call("doc.outline", json!({}))["complete"], false);
    script.gate.open();
    while let Some(job) = script.running().first().cloned() {
        script.session.wait_job(&job, None).unwrap();
    }
    script.assert_outline(&NEW_NAMES);
}

#[test]
fn the_ask_cancels_the_job_of_the_old_text_and_starts_one_that_is_not_started_twice() {
    let mut script = Script::looking();
    script.reload(NEW);
    script.call("doc.outline", json!({}));
    let jobs = script.jobs();
    let pair = |job: &str, state: &str| (job.to_owned(), state.to_owned());
    assert_eq!(jobs, [pair("j1", "cancelled"), pair("j2", "running")]);
    script.call("sym.outline", json!({}));
    script.call("doc.outline", json!({}));
    assert_eq!(script.jobs(), jobs);
}

#[test]
fn a_job_for_the_new_text_that_the_reader_cancelled_is_not_started_again() {
    let mut script = Script::looking();
    script.reload(NEW);
    script.call("doc.outline", json!({}));
    let job = script.running().remove(0);
    assert_ne!(job, "j1", "a job for the new text");
    script.call("job.cancel", json!({ "job": job }));
    let jobs = script.jobs();
    for command in ["doc.outline", "sym.outline", "doc.outline"] {
        assert_eq!(script.call(command, json!({}))["complete"], false);
    }
    assert_eq!(script.jobs(), jobs);
    script.open_and_run_to_the_end();
    assert_eq!(script.upgraded(), Vec::<Vec<String>>::new());
}
