//! The results of a project search (`search.tree`), as the client
//! follows them: what the status line says while the search runs and
//! once it has finished, and `view.goto target=result`, the step from
//! one match to the next without going back to the list.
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
//!
//! **The step.** The session holds one results document of a project
//! search, `results:search.tree`, open while the reader is elsewhere;
//! its match links are those whose target ends in `:<line>:<col>`, in
//! document order (a file's line links to the path alone). The client
//! keeps the target of the match last followed from the list
//! ([`note_followed`], by `view.follow`) or gone to by a step, and
//! [`step`] takes the match so many further on or back: with none kept,
//! or one the next search no longer lists, `next` counts from before
//! the first and `prev` from after the last. It goes there with
//! `nav.goto`, the path with `%25` made `%` again: a jump, one history
//! entry, the matched file current, the list never current in between,
//! as `nav.follow` would have it, which takes links of the current
//! document only.

use std::sync::mpsc::Receiver;

use pathlamp_core::command::{Context, Error, Event as Published, RegisterError, Registry};
use pathlamp_core::{Session, check_untyped};
use serde_json::{Value, json};

use crate::view::ViewState;

/// The id of the one results document of a project search.
const DOCUMENT: &str = "results:search.tree";

/// The client's bookkeeping of project searches.
pub(crate) struct Results {
    /// The session's `search.*` events.
    events: Receiver<Published>,
    /// The target of the match last followed or gone to.
    followed: Option<String>,
}

/// Registers the [`Results`] slot, subscribed to the session's
/// `search.*` events from the start, so that no search is missed.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let events = registry.bus().subscribe_in_process("search.*");
    registry.insert_state(Results {
        events,
        followed: None,
    })
}

/// A match link's target, `<path>:<line>:<col>`, as the place it names;
/// `None` for any other target.
fn place(target: &str) -> Option<(String, u64, u64)> {
    let mut parts = target.rsplitn(3, ':');
    let col = parts.next()?.parse().ok()?;
    let line = parts.next()?.parse().ok()?;
    let path = parts.next()?.replace("%25", "%");
    Some((path, line, col))
}

/// `view.follow` is following the link `link` of the current document:
/// when that is the results of a project search and the link a match's,
/// its target is kept for [`step`].
pub(crate) fn note_followed(context: &mut Context<'_, ViewState>, link: &str) {
    if context.state_mut().active().id() != Some(DOCUMENT) {
        return;
    }
    let Ok(links) = context.dispatch("doc.links", json!({})) else {
        return;
    };
    let target = links["links"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|found| found["id"] == link)
        .and_then(|found| found["target"].as_str())
        .filter(|target| place(target).is_some())
        .map(str::to_owned);
    if let (Some(target), Some(results)) = (target, context.other_state::<Results>()) {
        results.followed = Some(target);
    }
}

fn no_result(message: impl Into<String>) -> Error {
    Error::nothing_to_do("view.no_result", message)
}

/// `view.goto target=result`: goes `steps` matches on (back, when
/// negative) from the one last followed or gone to, with `nav.goto`,
/// and returns where that went.
pub(crate) fn step(context: &mut Context<'_, ViewState>, steps: i64) -> Result<Value, Error> {
    let links = context
        .dispatch("doc.links", json!({ "path": DOCUMENT }))
        .map_err(|_| no_result("no project search results are open: search the project first"))?;
    let matches: Vec<&str> = links["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|link| link["target"].as_str())
        .filter(|target| place(target).is_some())
        .collect();
    let followed = context
        .other_state::<Results>()
        .and_then(|results| results.followed.clone());
    let from = followed.and_then(|kept| matches.iter().position(|target| *target == kept));
    let len = i64::try_from(matches.len()).unwrap_or(i64::MAX);
    let to = match from {
        Some(at) => i64::try_from(at).unwrap_or(i64::MAX).saturating_add(steps),
        None if steps > 0 => steps - 1,
        None => len.saturating_add(steps),
    };
    let Some(target) = usize::try_from(to).ok().and_then(|to| matches.get(to)) else {
        return Err(no_result(match (matches.len(), steps > 0) {
            (0, _) => "the project search found no match".to_owned(),
            (n, true) => format!("no result after this one: the last of {n}"),
            (n, false) => format!("no result before this one: the first of {n}"),
        }));
    };
    let target = (*target).to_owned();
    let (path, line, col) = place(&target).expect("a match's target");
    check_untyped(context.registry_mut(), &path)?;
    let location = context.dispatch(
        "nav.goto",
        json!({ "path": path, "line": line, "col": col }),
    )?;
    if let Some(results) = context.other_state::<Results>() {
        results.followed = Some(target);
    }
    Ok(location)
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
    fn a_match_target_is_a_path_a_line_and_a_column() {
        assert_eq!(
            place("/p/100%25/a:b.rs:12:3"),
            Some(("/p/100%/a:b.rs".to_owned(), 12, 3))
        );
        assert_eq!(place("/p/a.rs"), None);
        assert_eq!(place("/p/a.rs:x:3"), None);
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
