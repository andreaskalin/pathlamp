//! An ask of `doc.links` that waits for the job that looks at the text
//! before: what becomes of it when that job is cancelled or fails, when
//! another document is current by then, and when implicit links are off
//! (release 5, links-after-a-reload-while-looked-for).

mod links_reload_common;

use std::sync::{Mutex, mpsc};

use links_reload_common::*;
use serde_json::json;

#[test]
fn an_ask_is_carried_out_also_when_another_document_is_current_by_then() {
    let mut script = Script::looking();
    let path = script.call("doc.info", json!({}))["path"].clone();
    let revision = script.reload(NEW);
    script.ask();
    script.call("help.open", json!({}));
    assert_ne!(script.call("doc.info", json!({}))["path"], path);
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.done().last(), Some(&(revision, 2)));
    script.call("doc.open", json!({ "path": path }));
    assert_complete_with(&script.ask(), &["docs/second.md", "docs/first.md"]);
}

/// The reader cancelled the look at the text before, not at this one.
#[test]
fn an_ask_is_carried_out_at_once_when_the_job_before_is_cancelled() {
    let mut script = Script::looking();
    let job = script.running()[0]["job"].clone();
    let revision = script.reload(NEW);
    script.ask();
    script.call("job.cancel", json!({ "job": job }));
    assert_eq!(script.running().len(), 1, "{:?}", script.jobs());
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.done(), [(revision, 2)]);
    assert_complete_with(&script.ask(), &["docs/second.md", "docs/first.md"]);

    script.reload(LAST);
    script.ask();
    script.run_to_the_end();
    assert_eq!(script.jobs().len(), 3, "nothing is left waiting");
}

#[test]
fn a_cancelled_look_at_the_new_text_is_not_started_again() {
    let mut script = Script::looking();
    script.reload(NEW);
    script.ask();
    for _ in 0..2 {
        let running = script.running();
        assert_eq!(running.len(), 1);
        script.call("job.cancel", json!({ "job": running[0]["job"] }));
    }
    script.ask();
    script.gate.open();
    script.turn();
    assert!(script.running().is_empty());
    assert_eq!(script.jobs().len(), 2);
}

#[test]
fn an_ask_is_carried_out_when_the_job_before_failed() {
    let mut script = Script::open("notes.md", OLD);
    let (fail, told) = mpsc::channel::<()>();
    let told = Mutex::new(told);
    script.session.hold_implicit_links(move || {
        let told = told.lock().unwrap_or_else(|e| e.into_inner()).recv();
        assert!(told.is_err(), "the job that is told to fail");
    });
    script.ask();
    let revision = script.reload(NEW);
    script.ask();
    fail.send(()).unwrap();
    drop(fail);
    script.turn();
    script.run_to_the_end();
    assert_eq!(script.done(), [(revision, 2)]);
}

/// Dropped, the ask counts for nothing: the next one starts a job.
#[test]
fn an_ask_dropped_with_the_option_off_can_be_made_again_with_it_on() {
    let option = |script: &mut Script, on: bool| {
        script.call(
            "config.set",
            json!({"name": "nav.implicit_links", "value": on}),
        );
    };
    let mut script = Script::looking();
    script.reload(NEW);
    script.ask();
    option(&mut script, false);
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.jobs().len(), 1);

    option(&mut script, true);
    assert_eq!(script.jobs().len(), 1, "nothing starts by itself");
    assert_eq!(script.ask()["complete"], false);
    script.run_to_the_end();
    assert_complete_with(&script.ask(), &["docs/second.md", "docs/first.md"]);
}
