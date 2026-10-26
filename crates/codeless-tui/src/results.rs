//! The results of a project search (`search.tree`), as the client
//! follows them: what the status line says while the search runs and
//! once it has finished.
//!
//! **The status line.** The client subscribes to the session's
//! `search.*` events when it is registered, and [`refresh`], in every
//! turn of the loop, turns the last event of a project search that
//! arrived into the message: `searching: 12 files, 40 matches` from a
//! `search.progressed`, then from its `search.finished` `40 matches in
//! 12 files`, `capped at 5000 matches` when the result says `capped`,
//! `search cancelled`, or the error of a search that failed. A project
//! search's progress is told by its `matches`, which a file name
//! search's (`search.files`, the same namespace) does not have; its end
//! by the command the job's status names. The message gives way to any
//! later one, as messages do. The events are published on the main
//! thread when the loop collects the job, and the job wakes the loop
//! for that, so no thread of the client's own is needed.

use std::sync::mpsc::Receiver;

use codeless_core::Session;
use codeless_core::command::{Event as Published, RegisterError, Registry};
use serde_json::Value;

use crate::view::ViewState;

/// The client's bookkeeping of project searches.
pub(crate) struct Results {
    /// The session's `search.*` events.
    events: Receiver<Published>,
}

/// Registers the [`Results`] slot, subscribed to the session's
/// `search.*` events from the start, so that no search is missed.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let events = registry.bus().subscribe_in_process("search.*");
    registry.insert_state(Results { events })
}

/// Takes the `search.*` events that arrived since the last turn: the
/// last one of a project search sets the status line's message.
pub(crate) fn refresh(session: &mut Session) {
    let Some(results) = session.state_mut::<Results>() else {
        return;
    };
    let told = results.events.try_iter().filter_map(|e| message(&e)).last();
    if let (Some(told), Some(view)) = (told, session.state_mut::<ViewState>()) {
        view.set_message(Some(told));
    }
}

/// What `event` tells of a project search, if it is one of its events.
fn message(event: &Published) -> Option<String> {
    let data = &event.data;
    match event.name.as_str() {
        "search.progressed" => {
            let progress = &data["progress"];
            let matches = progress["matches"].as_u64()?;
            let files = progress["files"].as_u64().unwrap_or(0);
            Some(format!(
                "searching: {}, {}",
                counted(files, "file", "files"),
                counted(matches, "match", "matches")
            ))
        }
        "search.finished" if data["command"] == "search.tree" => match data["state"].as_str()? {
            "done" => Some(finished(&data["result"])),
            "cancelled" => Some("search cancelled".to_owned()),
            "error" => Some(format!(
                "search failed: {}",
                data["error"]["message"].as_str().unwrap_or("unknown error")
            )),
            _ => None,
        },
        _ => None,
    }
}

/// What the result of a project search that is done says.
fn finished(result: &Value) -> String {
    let matches = result["matches"].as_u64().unwrap_or(0);
    if result["capped"] == true {
        return format!("capped at {}", counted(matches, "match", "matches"));
    }
    let files = result["files"].as_array().map_or(0, Vec::len);
    format!(
        "{} in {}",
        counted(matches, "match", "matches"),
        counted(files as u64, "file", "files")
    )
}

/// `count` and the word, singular for one.
fn counted(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn event(name: &str, data: Value) -> Published {
        Published {
            name: name.to_owned(),
            seq: 0,
            data,
        }
    }

    #[test]
    fn one_match_in_one_file_is_singular() {
        let done = event(
            "search.finished",
            json!({"command": "search.tree", "state": "done",
                   "result": {"matches": 1, "files": [{"path": "a.rs", "matches": 1}]}}),
        );
        assert_eq!(message(&done).as_deref(), Some("1 match in 1 file"));
        let running = event(
            "search.progressed",
            json!({"progress": {"files": 1, "matches": 1, "batch": []}}),
        );
        assert_eq!(
            message(&running).as_deref(),
            Some("searching: 1 file, 1 match")
        );
    }

    #[test]
    fn a_failed_search_tells_its_error() {
        let failed = event(
            "search.finished",
            json!({"command": "search.tree", "state": "error",
                   "error": {"code": 1003, "message": "cannot read"}}),
        );
        assert_eq!(
            message(&failed).as_deref(),
            Some("search failed: cannot read")
        );
    }

    #[test]
    fn no_match_is_a_result_too() {
        let none = event(
            "search.finished",
            json!({"command": "search.tree", "state": "done",
                   "result": {"matches": 0, "files": []}}),
        );
        assert_eq!(message(&none).as_deref(), Some("0 matches in 0 files"));
    }
}
