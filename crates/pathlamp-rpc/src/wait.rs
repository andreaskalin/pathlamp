//! `job.wait` on the connection thread (`docs/decisions.md`, P19, P20).
//!
//! The dispatcher has no deferred replies, so a wait cannot happen in
//! the main loop. The connection thread subscribes to `job.finished`
//! first, then asks the loop for `job.status` through the sink like any
//! other request: a finished job is answered from the status, a running
//! one from its `job.finished` event, which carries the same status.
//! Subscribing first means the event cannot slip between the two. It
//! can still be lost to the bound of the subscription's queue (a burst
//! of other events while the status reply is in flight), so the status
//! is asked again when a [`STOP_CHECK`] slice ends without an event,
//! which includes the slice before a deadline, and when the `seq` of an
//! event shows a gap. The loop sees ordinary `job.status` requests and
//! nothing else; only this connection waits.
//!
//! A server shutting down ends the wait within [`STOP_CHECK`]; the
//! request is then not answered, like a line not yet read.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use pathlamp_command::{Bus, Error as CommandError};
use serde_json::{Value, json};

use crate::Sink;

/// How often a wait looks at whether the server is shutting down.
const STOP_CHECK: Duration = Duration::from_millis(50);

/// The outcome of waiting: the job's result, or the error to answer.
pub(crate) type Outcome = Result<Value, CommandError>;

/// Handles `request` if it is a single `job.wait` request. The outer
/// `Option` is whether it was handled; the inner is the response line,
/// absent for a notification. `Some(None)` also when the sink is gone
/// or the server stops: nothing is answered.
pub(crate) fn handle(
    request: &Value,
    bus: &Bus,
    sink: &dyn Sink,
    stop: &AtomicBool,
) -> Option<Option<String>> {
    if request.get("method")?.as_str()? != "job.wait" {
        return None;
    }
    let outcome = match params(request.get("params")) {
        Ok((job, timeout)) => match wait(&job, timeout, bus, sink, stop) {
            Some(outcome) => outcome,
            None => return Some(None),
        },
        Err(error) => Err(error),
    };
    let Some(id) = request.get("id").cloned() else {
        return Some(None);
    };
    let response = match outcome {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
    };
    Some(Some(response.to_string()))
}

/// `job` and `timeout_ms`, checked as the dispatcher would.
fn params(params: Option<&Value>) -> Result<(String, Option<Duration>), CommandError> {
    let invalid = |message: &str| CommandError::invalid_params("rpc.invalid_params", message);
    let params = match params {
        None | Some(Value::Null) => &json!({}),
        Some(params @ Value::Object(_)) => params,
        Some(_) => return Err(invalid("parameters of `job.wait` must be a named object")),
    };
    let unknown: Vec<&String> = params
        .as_object()
        .into_iter()
        .flat_map(|map| map.keys())
        .filter(|key| *key != "job" && *key != "timeout_ms")
        .collect();
    if !unknown.is_empty() {
        let names: Vec<String> = unknown.iter().map(|k| format!("`{k}`")).collect();
        return Err(CommandError::invalid_params(
            "rpc.unknown_param",
            format!("`job.wait` has no parameter {}", names.join(", ")),
        )
        .with_data("keys", json!(unknown)));
    }
    let job = params
        .get("job")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("`job` is required and must be a string"))?;
    let timeout = match params.get("timeout_ms") {
        None | Some(Value::Null) => None,
        Some(ms) => {
            Some(Duration::from_millis(ms.as_u64().ok_or_else(|| {
                invalid("`timeout_ms` must be a non-negative integer")
            })?))
        }
    };
    Ok((job.to_owned(), timeout))
}

/// Waits for `job`; `None` when the sink is gone or the server stops.
pub(crate) fn wait(
    job: &str,
    timeout: Option<Duration>,
    bus: &Bus,
    sink: &dyn Sink,
    stop: &AtomicBool,
) -> Option<Outcome> {
    let deadline = timeout.map(|t| Instant::now() + t);
    let finished = bus.subscribe("job.finished");
    match status(job, sink)? {
        Ok(first) => {
            if let Some(outcome) = outcome(&first) {
                return Some(outcome);
            }
        }
        Err(error) => return Some(Err(error)),
    }
    let mut previous = None;
    loop {
        if stop.load(Ordering::SeqCst) {
            return None;
        }
        let slice = match deadline {
            None => STOP_CHECK,
            Some(deadline) => deadline
                .saturating_duration_since(Instant::now())
                .min(STOP_CHECK),
        };
        let ask_again = match finished.recv_timeout(slice) {
            Ok(event) => {
                let dropped = gap(previous, event.seq);
                previous = Some(event.seq);
                if event.data.get("job").and_then(Value::as_str) == Some(job)
                    && let Some(outcome) = outcome(&event.data)
                {
                    return Some(outcome);
                }
                dropped
            }
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => return Some(Err(timed_out(job))),
        };
        if ask_again {
            match status(job, sink)? {
                Ok(again) => {
                    if let Some(outcome) = outcome(&again) {
                        return Some(outcome);
                    }
                }
                Err(error) => return Some(Err(error)),
            }
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Some(Err(timed_out(job)));
        }
    }
}

/// The error of a wait that ran out of time.
fn timed_out(job: &str) -> CommandError {
    CommandError::cancelled("job.timeout", format!("job `{job}` did not finish in time"))
        .with_data("job", job.into())
}

/// The error of a job that was cancelled.
pub(crate) fn cancelled(job: &str) -> CommandError {
    CommandError::cancelled("job.cancelled", format!("job `{job}` was cancelled"))
        .with_data("job", job.into())
}

/// `job.status` of `job`; `None` when the sink is gone.
fn status(job: &str, sink: &dyn Sink) -> Option<Outcome> {
    ask("job.status", json!({ "job": job }), sink)
}

/// What the loop answers to `method`, asked through the sink like any
/// other request; `None` when the sink is gone.
pub(crate) fn ask(method: &str, params: Value, sink: &dyn Sink) -> Option<Outcome> {
    let request = json!({"jsonrpc": "2.0", "id": 0, "method": method, "params": params});
    let response: Value = serde_json::from_str(&deliver(request.to_string(), sink)?).ok()?;
    Some(match response.get("error") {
        Some(error) => Err(serde_json::from_value(error.clone())
            .unwrap_or_else(|e| CommandError::internal("rpc.invalid_response", e.to_string()))),
        None => Ok(response.get("result").cloned().unwrap_or(Value::Null)),
    })
}

/// The response line to the request `line`; `None` when there is none, or
/// the sink is gone.
pub(crate) fn deliver(line: String, sink: &dyn Sink) -> Option<String> {
    let (reply, response) = mpsc::channel();
    if !sink.deliver(line, reply) {
        return None;
    }
    response.recv().ok()
}

/// What a job with this status gives a waiter: its result, its error,
/// 1005 when it was cancelled; `None` while it runs.
fn outcome(status: &Value) -> Option<Outcome> {
    let job = status
        .get("job")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match status.get("state")?.as_str()? {
        "done" => Some(Ok(status.get("result").cloned().unwrap_or(Value::Null))),
        "error" => Some(Err(status
            .get("error")
            .and_then(|error| serde_json::from_value(error.clone()).ok())
            .unwrap_or_else(|| {
                CommandError::internal("job.missing_error", format!("job `{job}` failed"))
            }))),
        "cancelled" => Some(Err(cancelled(job))),
        _ => None,
    }
}

/// Whether `seq` follows `previous` with events missing in between. The
/// first event received sets the baseline.
fn gap(previous: Option<u64>, seq: u64) -> bool {
    previous.is_some_and(|previous| seq != previous + 1)
}

#[cfg(test)]
mod tests {
    use super::gap;

    #[test]
    fn the_first_event_sets_the_baseline() {
        assert!(!gap(None, 17));
    }

    #[test]
    fn the_next_seq_is_no_gap() {
        assert!(!gap(Some(5), 6));
    }

    #[test]
    fn a_skipped_seq_is_a_gap() {
        assert!(gap(Some(5), 7));
        assert!(gap(Some(5), 1030));
    }
}
