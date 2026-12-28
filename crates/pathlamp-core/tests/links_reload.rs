//! A markdown file reloaded while the job that looks for its links still
//! works on the text before: the `doc.links` asked meanwhile is carried out
//! when that job has ended, so a script need ask only once (release 5,
//! links-after-a-reload-while-looked-for).

mod links_reload_common;

use links_reload_common::*;

const NEW_TARGETS: [&str; 2] = ["docs/second.md", "docs/first.md"];

#[test]
fn links_asked_once_after_a_reload_are_there_when_the_jobs_have_ended() {
    let mut script = Script::looking();
    script.reload(NEW);
    assert_eq!(script.ask()["complete"], false);
    script.gate.open();
    script.run_to_the_end();
    assert_complete_with(&script.ask(), &NEW_TARGETS);
}

/// What a script waits for that listens to events.
#[test]
fn doc_finished_comes_for_the_new_text() {
    let mut script = Script::looking();
    let revision = script.reload(NEW);
    assert_eq!(script.ask()["complete"], false);
    script.gate.open();
    script.run_to_the_end();
    let done = script.done();
    assert_eq!(done.last(), Some(&(revision, 2)), "done: {done:?}");
}

/// What a script waits for that waits for jobs, as `job.wait` does.
#[test]
fn waiting_for_the_jobs_that_run_is_enough() {
    let mut script = Script::looking();
    script.reload(NEW);
    assert_eq!(script.ask()["complete"], false);
    script.gate.open();
    while let Some(job) = script.running().first() {
        let job = job["job"].as_str().unwrap().to_owned();
        script.session.wait_job(&job, None).unwrap();
    }
    assert_complete_with(&script.ask(), &NEW_TARGETS);
}

#[test]
fn many_reloads_start_one_more_job_for_the_last_text() {
    let mut script = Script::looking();
    let mut revision = 0;
    for text in [NEW, OLD, LAST] {
        revision = script.reload(text);
        assert_eq!(script.ask()["complete"], false);
        assert_eq!(script.running().len(), 1);
    }
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.jobs().len(), 2, "{:?}", script.jobs());
    let done = script.done();
    assert_eq!(done.last(), Some(&(revision, 1)), "done: {done:?}");
    assert_complete_with(&script.ask(), &["docs/third.md"]);
}

#[test]
fn a_reload_while_that_one_more_job_runs_is_carried_out_too() {
    let mut script = Script::looking();
    script.reload(NEW);
    assert_eq!(script.ask()["complete"], false);
    script.gate.release(1);
    script.turn();
    assert_eq!(script.running().len(), 1, "the job for the new text");
    script.gate.wait_arrived(2);
    let revision = script.reload(LAST);
    assert_eq!(script.ask()["complete"], false);
    assert_eq!(script.running().len(), 1);
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.jobs().len(), 3, "{:?}", script.jobs());
    let done = script.done();
    assert_eq!(done.last(), Some(&(revision, 1)), "done: {done:?}");
    assert_complete_with(&script.ask(), &["docs/third.md"]);
}
