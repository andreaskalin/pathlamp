//! What the tests of a large file that is read again share (release 5,
//! large-file-read-again): a file that was parsed before the session had a
//! loop, whose `doc.read` jobs wait at a gate from then on, beside a session
//! without a loop, which reloads at once. Nothing waits on a clock but the
//! watchdogs, which only fail a test that hangs.
#![allow(dead_code)]

use std::time::{Duration, Instant};

#[path = "../large_file_common/mod.rs"]
mod large_file_common;
pub use large_file_common::*;
use serde_json::{Value, json};

/// Less than the watchdogs of `large_file_common`: what these tests wait
/// for never comes without the job of a reload.
const SOON: Duration = Duration::from_secs(10);

/// `reader`'s file parsed at revision 1, and then a loop.
pub fn parsed(path: &str) -> Reader {
    let mut reader = Reader::at_once();
    let opened = reader.open(path);
    assert_eq!(opened["revision"], 1, "{opened}");
    assert_eq!(opened.get("job"), None, "{opened}");
    reader.stream();
    reader.events("");
    reader
}

/// The project, the path of its file `name` with `text`, and a reader of it.
pub fn reading_again(name: &str, text: &str) -> (Project, String, Reader) {
    let project = Project::new();
    let path = project.file(name, text);
    let reader = parsed(&path);
    (project, path, reader)
}

/// `info` as every command but `doc.info` gives it.
pub fn plain_info(mut info: Value) -> Value {
    info.as_object_mut().unwrap().remove("unwatched");
    info
}

/// `doc.info` of the file at `path`, without what only that command says.
#[track_caller]
pub fn info(reader: &mut Reader, path: &str) -> Value {
    plain_info(reader.info(path))
}

/// `old`, the info of a document, with the job that reads its file again.
pub fn with_job(mut old: Value, job: &Value) -> Value {
    old["complete"] = json!(false);
    old["job"] = job.clone();
    old
}

/// Reloads the file at `path`: the answer is `old`, the info of the document
/// that stays open, with a job, whose id is returned.
#[track_caller]
pub fn reload_begins(reader: &mut Reader, path: &str, old: &Value) -> String {
    let answer = reader.call("doc.reload", json!({ "path": path }));
    let job = answer["job"].clone();
    assert!(job.is_string(), "no job reads the file: {answer}");
    assert_eq!(answer, with_job(old.clone(), &job));
    job.as_str().unwrap().to_owned()
}

/// Turns the loop until `there`.
#[track_caller]
pub fn until(reader: &mut Reader, what: &str, mut there: impl FnMut(&mut Reader) -> bool) {
    let give_up = Instant::now() + SOON;
    while !there(reader) {
        assert!(Instant::now() < give_up, "never: {what}");
        std::thread::yield_now();
        reader.session.collect_jobs();
    }
}

/// How many jobs that read the file have ended.
fn ended(reader: &mut Reader) -> usize {
    let states = reader.states(READ);
    states.iter().filter(|state| *state != "running").count()
}

/// Lets the oldest held job go, and turns the loop until that has ended: in
/// the turn that takes it in, and in no later one.
#[track_caller]
pub fn release_one(reader: &mut Reader) {
    let before = ended(reader);
    reader.gate.release(1);
    until(reader, "the job ends", |reader| ended(reader) > before);
}

/// The text of the current document.
pub fn text(reader: &Reader) -> String {
    reader.document().text.text().to_owned()
}

/// No event.
pub fn none() -> [Value; 0] {
    []
}
