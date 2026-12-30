//! `doc.open`, `nav.goto` and `doc.reload` of a large file on the connection
//! thread (`docs/decisions.md`, P128).
//!
//! The loop opens a large file as plain text at once, and a job parses it.
//! A script is to get the parsed document, so the connection thread
//! delivers the request as it came, and when a job then reads the file it
//! waits for that job as `job.wait` does ([`wait::wait`]), without a time
//! limit, before it answers. The loop sees ordinary requests and nothing else.
//!
//! **An opening.** What has become of the file is asked with `doc.info` and
//! not told by how the job ended: it may be parsed, still the text (the job
//! failed or was cancelled), reloaded, closed, or closed and opened again, and
//! then another job is waited for. A file that is read again is not waited
//! for: the document that is open is whole ([`stand_in_job`]).
//!
//! **A reload** is answered with the result of its job, which is what
//! `doc.reload` answers when it needs none. That result names the next job when
//! the file changed meanwhile, which is waited for too, until none reads the
//! file. A job that ends without a document is an error, unless the file came
//! to a new revision without it.
//!
//! A notification waits too, so that what follows it on the connection
//! finds the document parsed. A server shutting down ends the wait without
//! an answer.

use std::sync::atomic::AtomicBool;

use pathlamp_command::{Bus, Error as CommandError};
use serde_json::{Value, json};

use crate::wait::Outcome;
use crate::{Sink, wait};

/// The commands whose document a job may still have to parse.
#[derive(Clone, Copy, PartialEq)]
enum Method {
    Open,
    Goto,
    Reload,
}

/// Handles `request`, which came as `line`, if it is a single `doc.open`,
/// `nav.goto` or `doc.reload` request. The outer `Option` is whether it was
/// handled; the inner is the response line, absent for a notification, and
/// when the sink is gone or the server stops.
pub(crate) fn handle(
    request: &Value,
    line: &str,
    bus: &Bus,
    sink: &dyn Sink,
    stop: &AtomicBool,
) -> Option<Option<String>> {
    let method = match request.get("method")?.as_str()? {
        "doc.open" => Method::Open,
        "nav.goto" => Method::Goto,
        "doc.reload" => Method::Reload,
        _ => return None,
    };
    if request.get("id").is_some() {
        return Some(answer(method, line.to_owned(), bus, sink, stop));
    }
    // With an id the loop says which file it was.
    let mut request = request.clone();
    request["id"] = json!(0);
    answer(method, request.to_string(), bus, sink, stop);
    Some(None)
}

/// The response line to the request `line`, a call of `method`, once no job
/// reads the file that it waits for.
fn answer(
    method: Method,
    line: String,
    bus: &Bus,
    sink: &dyn Sink,
    stop: &AtomicBool,
) -> Option<String> {
    let response = wait::deliver(line, sink)?;
    let mut answer: Value = serde_json::from_str(&response).unwrap_or_default();
    let first = &answer["result"];
    let Some(path) = first["path"].as_str().map(str::to_owned) else {
        return Some(response);
    };
    let wait = |job: &str| wait::wait(job, None, bus, sink, stop);
    let info = || info(&path, sink);
    let ended = match method {
        Method::Reload => {
            let Some(job) = reading_job(first) else {
                return Some(response);
            };
            reloaded(job, first["revision"].as_u64(), wait, info)?
        }
        Method::Open | Method::Goto => {
            let job = if method == Method::Open {
                stand_in_job(first)
            } else {
                info()?.ok().as_ref().and_then(stand_in_job)
            };
            let Some(job) = job else {
                return Some(response);
            };
            opened(job, wait, info)?
        }
    };
    let id = answer["id"].take();
    let answer = match ended {
        Ok(_) if method == Method::Goto => return Some(response),
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
    };
    Some(answer.to_string())
}

/// The info of the file that `job` parses for the first time, once it is
/// there.
fn opened(
    mut job: String,
    wait: impl Fn(&str) -> Option<Outcome>,
    info: impl Fn() -> Option<Outcome>,
) -> Option<Outcome> {
    loop {
        // Its outcome is in the info, or it was closed.
        let _ = wait(&job)?;
        match info()? {
            Ok(info) => match stand_in_job(&info) {
                Some(another) => job = another,
                None => return Some(Ok(info)),
            },
            Err(_) => return Some(Err(wait::cancelled(&job))),
        }
    }
}

/// What `doc.reload` answers for the file that `job` reads, and whose
/// document had `revision` then, once no job reads it.
fn reloaded(
    mut job: String,
    mut revision: Option<u64>,
    wait: impl Fn(&str) -> Option<Outcome>,
    info: impl Fn() -> Option<Outcome>,
) -> Option<Outcome> {
    loop {
        let error = match wait(&job)? {
            Ok(result) => match reading_job(&result) {
                Some(next) => {
                    revision = result["revision"].as_u64();
                    job = next;
                    continue;
                }
                None => return Some(unread(&result).map_or(Ok(result), Err)),
            },
            Err(error) => error,
        };
        let Ok(info) = info()? else {
            return Some(Err(wait::cancelled(&job)));
        };
        match reading_job(&info) {
            Some(next) => job = next,
            // Reloaded by another that needed no job, or whose job has ended.
            None if info["revision"].as_u64() > revision => return Some(Ok(info)),
            None => return Some(Err(error)),
        }
    }
}

/// Why the file could not be read once more after the job with this
/// `result`, if so.
fn unread(result: &Value) -> Option<CommandError> {
    let error = result.get("unread")?;
    serde_json::from_value(error.clone()).ok()
}

/// `doc.info` of the open document at `path`, without what no other command
/// says; `None` when the sink is gone.
fn info(path: &str, sink: &dyn Sink) -> Option<Outcome> {
    let info = wait::ask("doc.info", json!({ "path": path }), sink)?;
    Some(info.map(|mut info| {
        if let Some(info) = info.as_object_mut() {
            info.remove("unwatched");
        }
        info
    }))
}

/// The job that reads the file `info` is of, while it runs.
fn reading_job(info: &Value) -> Option<String> {
    if info.get("complete")? != &json!(false) {
        return None;
    }
    info.get("job")?.as_str().map(str::to_owned)
}

/// The job that parses the file `info` is of for the first time: until then
/// its document is of kind `text`, at the revision a file is opened with.
fn stand_in_job(info: &Value) -> Option<String> {
    let opened = info["kind"] == "text" && info["revision"] == 1;
    reading_job(info).filter(|_| opened)
}
