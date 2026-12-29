//! `doc.open` and `nav.goto` of a large file on the connection thread
//! (`docs/decisions.md`, P128).
//!
//! The loop opens a large file as plain text at once, and a job parses it.
//! A script is to get the parsed document, so the connection thread
//! delivers the request as it came, and when a job then reads the file it
//! waits for that job as `job.wait` does ([`wait::wait`]), without a time
//! limit, before it answers. What has become of the file is asked with
//! `doc.info` and not told by how the job ended: it may be parsed, still the
//! text (the job failed or was cancelled), reloaded, closed, or closed and
//! opened again, and then another job is waited for. The loop sees ordinary
//! requests and nothing else.
//!
//! A notification waits too, so that what follows it on the connection
//! finds the document parsed. A server shutting down ends the wait without
//! an answer.

use std::sync::atomic::AtomicBool;

use pathlamp_command::Bus;
use serde_json::{Value, json};

use crate::{Sink, wait};

/// Handles `request`, which came as `line`, if it is a single `doc.open` or
/// `nav.goto` request. The outer `Option` is whether it was handled; the
/// inner is the response line, absent for a notification, and when the sink
/// is gone or the server stops.
pub(crate) fn handle(
    request: &Value,
    line: &str,
    bus: &Bus,
    sink: &dyn Sink,
    stop: &AtomicBool,
) -> Option<Option<String>> {
    let opens = match request.get("method")?.as_str()? {
        "doc.open" => true,
        "nav.goto" => false,
        _ => return None,
    };
    if request.get("id").is_some() {
        return Some(answer(opens, line.to_owned(), bus, sink, stop));
    }
    // With an id the loop says which file it opened.
    let mut request = request.clone();
    request["id"] = json!(0);
    answer(opens, request.to_string(), bus, sink, stop);
    Some(None)
}

/// The response line to the request `line`, a `doc.open` when it `opens`,
/// else a `nav.goto`, once no job reads the file.
fn answer(
    opens: bool,
    line: String,
    bus: &Bus,
    sink: &dyn Sink,
    stop: &AtomicBool,
) -> Option<String> {
    let response = wait::deliver(line, sink)?;
    let mut answer: Value = serde_json::from_str(&response).unwrap_or_default();
    let Some(path) = answer["result"]["path"].as_str().map(str::to_owned) else {
        return Some(response);
    };
    let info = || wait::ask("doc.info", json!({ "path": path }), sink);
    let first = if opens {
        reading_job(&answer["result"])
    } else {
        info()?.ok().as_ref().and_then(reading_job)
    };
    let Some(mut job) = first else {
        return Some(response);
    };
    let ended = loop {
        // Its outcome is in the info, or it was closed.
        let _ = wait::wait(&job, None, bus, sink, stop)?;
        match info()? {
            Ok(info) => match reading_job(&info) {
                Some(another) => job = another,
                None => break Ok(info),
            },
            Err(_) => break Err(wait::cancelled(&job)),
        }
    };
    let id = answer["id"].take();
    let answer = match ended {
        Ok(_) if !opens => return Some(response),
        Ok(mut info) => {
            if let Some(info) = info.as_object_mut() {
                // Only `doc.info` says it.
                info.remove("unwatched");
            }
            json!({"jsonrpc": "2.0", "id": id, "result": info})
        }
        Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
    };
    Some(ascii(&answer))
}

/// The job that parses the file `info` is of, while it runs.
fn reading_job(info: &Value) -> Option<String> {
    if info.get("complete")? != &json!(false) {
        return None;
    }
    info.get("job")?.as_str().map(str::to_owned)
}

/// `value` as one line of JSON that is safe to write to a terminal: every
/// character that is not printable ASCII is escaped, which only strings
/// have. The core's `encode` leaves the harmless ones as they are; this
/// crate does not know which they are.
fn ascii(value: &Value) -> String {
    let mut line = String::new();
    for c in value.to_string().chars() {
        if matches!(c, ' '..='~') {
            line.push(c);
            continue;
        }
        for unit in c.encode_utf16(&mut [0; 2]) {
            line.push_str(&format!("\\u{unit:04x}"));
        }
    }
    line
}
