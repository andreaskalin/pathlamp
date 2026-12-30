//! A large file that changes while a job reads it (release 5,
//! large-file-read-again): the change is remembered, once, and the last text
//! has a job of its own when the one that runs has ended, whose document is
//! taken in. Closing the file, `job.cancel` and a text that needs no job end
//! it all.

mod large_again_common;

use std::fs;
use std::sync::atomic::Ordering;

use large_again_common::*;
use serde_json::{Value, json};

/// The table with a row more at its end: version `n` of the file.
fn version(n: usize) -> String {
    format!("{}last,row {n},x,1,y\n", csv())
}

/// The line that version `n` differs in from any other version.
fn last_line() -> usize {
    version(0).lines().count()
}

/// The data of `doc.reloaded` for `revision` of the table, whose reader is
/// at its start.
fn reloaded(path: &str, revision: usize, line: Option<usize>) -> Value {
    let mut told = json!({"path": path, "revision": revision, "stage": "exact"});
    if let Some(line) = line {
        told["line"] = json!(line);
    }
    told
}

/// Writes versions `from` to `to` one after another, and reloads the file
/// after each: every answer is `now`, with the job that runs already.
#[track_caller]
fn changes(project: &Project, reader: &mut Reader, path: &str, now: &Value, n: [usize; 2]) {
    for n in n[0]..=n[1] {
        project.file("big.csv", &version(n));
        let answer = reader.call("doc.reload", json!({ "path": path }));
        assert_eq!(&answer, now, "version {n}");
    }
}

/// The big table being read again as version 1, and the info of it with
/// its job.
fn read_again() -> (Project, String, Reader, Value) {
    let (project, path, mut reader) = reading_again("big.csv", &csv());
    let old = info(&mut reader, &path);
    project.file("big.csv", &version(1));
    let job = reload_begins(&mut reader, &path, &old);
    let now = with_job(old, &json!(job));
    (project, path, reader, now)
}

#[test]
fn ten_changes_give_one_job_more_and_the_last_text() {
    let (project, path, mut reader, now) = read_again();
    changes(&project, &mut reader, &path, &now, [2, 10]);
    reader.turn_often();
    assert_eq!(reader.states(READ), ["running"]);
    assert_eq!(reader.events("doc.reloaded"), none());

    release_one(&mut reader);
    // In that very turn: at no time is the file taken for whole.
    assert_eq!(reader.states(READ), ["done", "running"]);
    assert!(text(&reader) == version(1), "what the first job had parsed");
    let told = reader.events("doc.reloaded");
    assert_eq!(told, [reloaded(&path, 2, Some(last_line()))]);
    let second = info(&mut reader, &path);
    assert_eq!(second["revision"], 2);
    assert_eq!(second["complete"], false, "{second}");
    let running = json!(reader.jobs(READ)[1].0);
    assert_eq!(second["job"], running);

    reader.release();
    reader.turn_often();
    assert_whole(&reader.info(&path), "table", 3);
    assert!(text(&reader) == version(10), "not the last text");
    let told = reader.events("doc.reloaded");
    assert_eq!(told, [reloaded(&path, 3, Some(last_line()))]);
    assert_eq!(reader.states(READ), ["done", "done"]);
}

/// A file that is written all the time is shown newer and newer.
#[test]
fn every_text_that_was_parsed_is_taken_in() {
    let (project, path, mut reader, mut now) = read_again();
    for round in 1..=3 {
        let next = 10 * round;
        changes(&project, &mut reader, &path, &now, [next, next + 2]);
        release_one(&mut reader);
        let parsed = if round == 1 { 1 } else { next - 8 };
        assert!(text(&reader) == version(parsed), "in round {round}");
        now = info(&mut reader, &path);
        assert_eq!(now["revision"], json!(round + 1), "{now}");
        assert_eq!(now["complete"], false, "{now}");
        assert_eq!(reader.states(READ).len(), round + 1);
    }
    reader.release();
    assert_whole(&reader.info(&path), "table", 5);
    assert!(text(&reader) == version(32));
    assert_eq!(reader.events("doc.reloaded").len(), 4);
}

/// The first opening is a job that reads the file like any other: its text
/// is exchanged for the document of that text, which is told without a line,
/// and then the changes are read.
#[test]
fn changes_during_the_opening_give_one_job_more_too() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    let opened = reader.open(&path);
    assert_reading(&opened);
    reader.events("");
    changes(&project, &mut reader, &path, &opened, [1, 10]);
    reader.turn_often();
    assert_eq!(reader.states(READ), ["running"]);
    assert!(text(&reader) == csv());

    release_one(&mut reader);
    assert_eq!(reader.states(READ), ["done", "running"]);
    let taken_in = info(&mut reader, &path);
    assert_eq!(taken_in["kind"], "table", "{taken_in}");
    assert_eq!(taken_in["revision"], 2, "{taken_in}");
    assert_eq!(taken_in["complete"], false, "{taken_in}");
    assert!(text(&reader) == csv());
    assert_eq!(reader.events("doc.reloaded"), [reloaded(&path, 2, None)]);

    reader.release();
    assert_whole(&reader.info(&path), "table", 3);
    assert!(text(&reader) == version(10));
    let told = reader.events("doc.reloaded");
    assert_eq!(told, [reloaded(&path, 3, Some(last_line()))]);
}

/// What the worker made is not lost when it had ended, and the loop had not
/// heard of it, before the change.
#[test]
fn a_change_after_the_worker_has_ended_is_read_too() {
    let (project, path, mut reader, _) = read_again();
    let (wake, woken) = std::sync::mpsc::channel();
    reader.session.set_job_waker(move || {
        let _ = wake.send(());
    });
    reader.gate.release(1);
    woken.recv_timeout(WATCHDOG).expect("the worker ends");
    project.file("big.csv", &version(2));
    reader.call("doc.reload", json!({ "path": path }));
    reader.release();
    assert_whole(&reader.info(&path), "table", 3);
    assert!(text(&reader) == version(2));
    assert_eq!(reader.events("doc.reloaded").len(), 2);
}

/// After the jobs are let go, and many turns: no job but those with
/// `states`, and nothing told.
#[track_caller]
fn nothing_more(reader: &mut Reader, states: &[&str]) {
    assert_eq!(reader.states(READ), states);
    reader.events("");
    reader.release();
    reader.turn_often();
    assert_eq!(reader.states(READ), states, "another job");
    assert_eq!(reader.events("doc.reloaded"), none());
}

#[test]
fn closing_the_file_ends_its_job_and_forgets_the_change() {
    for opening in [true, false] {
        let (project, path, mut reader, now) = if opening {
            let project = Project::new();
            let path = project.file("big.csv", &csv());
            let mut reader = Reader::held();
            let now = reader.open(&path);
            (project, path, reader, now)
        } else {
            read_again()
        };
        changes(&project, &mut reader, &path, &now, [2, 3]);
        reader.call("doc.close", json!({ "path": path }));
        nothing_more(&mut reader, &["cancelled"]);
        let list = reader.call("doc.list", json!({}));
        assert_eq!(list, json!({"documents": []}));
    }
}

#[test]
fn closed_and_opened_again_the_file_is_read_once() {
    let (project, path, mut reader, now) = read_again();
    changes(&project, &mut reader, &path, &now, [2, 3]);
    reader.call("doc.close", json!({ "path": path }));
    let opened = reader.open(&path);
    assert_reading(&opened);
    reader.release();
    reader.turn_often();
    assert_whole(&reader.info(&path), "table", 2);
    assert!(text(&reader) == version(3));
    assert_eq!(reader.states(READ), ["cancelled", "done"]);
}

#[test]
fn job_cancel_forgets_the_change_too() {
    let (project, path, mut reader, now) = read_again();
    changes(&project, &mut reader, &path, &now, [2, 3]);
    reader.call("job.cancel", json!({"job": now["job"]}));
    nothing_more(&mut reader, &["cancelled"]);
    assert_whole(&reader.info(&path), "table", 1);
    assert!(text(&reader) == csv());
}

#[test]
fn job_cancel_during_the_opening_forgets_the_change_too() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    let opened = reader.open(&path);
    changes(&project, &mut reader, &path, &opened, [2, 3]);
    reader.call("job.cancel", json!({"job": opened["job"]}));
    nothing_more(&mut reader, &["cancelled"]);
    assert_whole(&reader.info(&path), "text", 1);
}

/// The reload of a text that needs no job, `name` with `now`, cancels the job
/// that reads the file, and what was remembered, and is there at once.
#[track_caller]
fn is_there_at_once(name: &str, old: &str, now: &str, kind: &str) {
    for remembered in [false, true] {
        let (project, path, mut reader) = reading_again(name, old);
        let before = info(&mut reader, &path);
        project.file(name, &format!("{old}\n"));
        reload_begins(&mut reader, &path, &before);
        if remembered {
            reader.call("doc.reload", json!({ "path": path }));
        }
        project.file(name, now);
        reader.events("");
        let reloaded = reader.call("doc.reload", json!({ "path": path }));
        assert_whole(&reloaded, kind, 2);
        assert!(reloaded["line"].is_u64(), "{reloaded}");
        assert_eq!(reader.events("doc.reloaded").len(), 1);
        assert!(text(&reader) == now);
        nothing_more(&mut reader, &["cancelled"]);
        assert_whole(&reader.info(&path), kind, 2);
        assert!(text(&reader) == now);
    }
}

#[test]
fn a_reload_to_a_small_text_cancels_the_job_and_is_at_once() {
    is_there_at_once("big.csv", &csv(), "a,b\n1,2\n", "table");
}

/// Its name has no extension: that it is markdown was told by its text.
#[test]
fn a_reload_to_a_plain_text_cancels_the_job_and_is_at_once() {
    is_there_at_once("NOTES", &markdown(), &plain(), "text");
}

/// The last text is what the file has when the job ends, not when it was
/// remembered: one that needs no job is there in the turn of the exchange.
#[test]
fn a_file_that_is_small_when_the_job_ends_is_read_at_once() {
    let (project, path, mut reader, now) = read_again();
    changes(&project, &mut reader, &path, &now, [2, 2]);
    project.file("big.csv", "a,b\n1,2\n");
    release_one(&mut reader);
    assert_eq!(reader.states(READ), ["done"]);
    assert_whole(&reader.info(&path), "table", 3);
    assert_eq!(text(&reader), "a,b\n1,2\n");
    assert_eq!(reader.events("doc.reloaded").len(), 2);
}

/// As after any reload that fails, the document that is there stays.
#[test]
fn a_file_that_is_gone_when_the_job_ends_leaves_what_was_parsed() {
    let (project, path, mut reader, now) = read_again();
    changes(&project, &mut reader, &path, &now, [2, 2]);
    fs::remove_file(&path).unwrap();
    release_one(&mut reader);
    assert_eq!(reader.states(READ), ["done"]);
    assert_whole(&reader.info(&path), "table", 2);
    assert!(text(&reader) == version(1));
}

/// A job that failed has ended, too: the change is read.
#[test]
fn a_change_remembered_by_a_job_that_fails_is_read() {
    let (project, path, mut reader, now) = read_again();
    changes(&project, &mut reader, &path, &now, [2, 3]);
    reader.gate.wait_arrived(1);
    reader.broken.store(true, Ordering::SeqCst);
    release_one(&mut reader);
    assert_eq!(reader.states(READ), ["error", "running"]);
    assert_eq!(info(&mut reader, &path)["revision"], 1);
    reader.broken.store(false, Ordering::SeqCst);
    reader.release();
    assert_whole(&reader.info(&path), "table", 2);
    assert!(text(&reader) == version(3));
}

/// Each file has its own job and its own change remembered.
#[test]
fn two_files_are_read_again_side_by_side() {
    let (project, path, mut reader, _) = read_again();
    let other = project.file("other.csv", "a,b\n1,2\n");
    let before = plain_info(reader.open(&other));
    project.file("other.csv", &version(7));
    reload_begins(&mut reader, &other, &before);
    project.file("big.csv", &version(2));
    reader.call("doc.reload", json!({ "path": path }));
    assert_eq!(reader.states(READ), ["running", "running"]);
    reader.release();
    assert_whole(&reader.info(&path), "table", 3);
    assert_whole(&reader.info(&other), "table", 2);
    assert_eq!(reader.states(READ), ["done", "done", "done"]);
}
