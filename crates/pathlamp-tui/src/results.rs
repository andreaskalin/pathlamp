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
//! document order (a file's line links to the path alone). The steps are
//! those of that list, or of the list narrowed from it (`&`) that the
//! reader was last in, as far as it is still open. The client
//! keeps the target of the match last followed from the list
//! ([`following`], by `view.follow`) or gone to by a step, and
//! [`step`] takes the match so many further on or back: with none kept,
//! or one the next search no longer lists, `next` counts from before
//! the first and `prev` from after the last. It goes there with
//! `nav.goto`, the path percent-decoded: a jump, one history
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

/// What the id of a list made by `search.filter_lines` begins with.
pub(crate) const FILTERED: &str = "results:filter_lines:";

/// The client's bookkeeping of project searches.
pub(crate) struct Results {
    /// The session's `search.*` events.
    events: Receiver<Published>,
    /// The list the steps are those of: [`DOCUMENT`], or one narrowed
    /// from it.
    list: String,
    /// The target of the match last followed or gone to.
    followed: Option<String>,
    /// Whether the session has just gone there and the view has not
    /// ([`take_arrived`]).
    arrived: bool,
}

/// Registers the [`Results`] slot, subscribed to the session's
/// `search.*` events from the start, so that no search is missed.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let events = registry.bus().subscribe_in_process("search.*");
    registry.insert_state(Results {
        events,
        list: DOCUMENT.to_owned(),
        followed: None,
        arrived: false,
    })
}

/// Whether `id` is the list of a project search, or a list narrowed
/// from it, however often.
fn of_the_search(id: &str) -> bool {
    id.trim_start_matches(FILTERED) == DOCUMENT
}

/// The reader is in the document `id`: the steps are those of it from now
/// on, when it is a list of the search.
fn reading(results: &mut Results, id: Option<&str>) {
    if let Some(id) = id.filter(|id| of_the_search(id))
        && results.list != id
    {
        id.clone_into(&mut results.list);
    }
}

/// [`reading`] the document the view is on, for a command that runs
/// before the loop has turned.
fn look(context: &mut Context<'_, ViewState>) {
    let id = context.state_mut().active().id().map(str::to_owned);
    if let Some(results) = context.other_state::<Results>() {
        reading(results, id.as_deref());
    }
}

/// A match link's target, `<path>:<line>:<col>`, as the place it names;
/// `None` for any other target.
fn place(target: &str) -> Option<(String, usize, usize)> {
    let mut parts = target.rsplitn(3, ':');
    let col = parts.next()?.parse().ok()?;
    let line = parts.next()?.parse().ok()?;
    let path = pathlamp_nav::percent_decode(parts.next()?);
    Some((path, line, col))
}

/// The place `(path, line, col)` of the match that a jump from the list has
/// just gone to, once: the view follows it as it does no other jump
/// ([`crate::far_hit`]).
pub(crate) fn take_arrived(session: &mut Session) -> Option<(String, usize, usize)> {
    let results = session.state_mut::<Results>()?;
    if !std::mem::take(&mut results.arrived) {
        return None;
    }
    place(results.followed.as_deref()?)
}

/// `view.follow` follows the link `link` of the current document with
/// `follow`: when that is the results of a project search and the link a
/// match's, its target is kept for [`step`].
pub(crate) fn following<T>(
    context: &mut Context<'_, ViewState>,
    link: &str,
    follow: impl FnOnce(&mut Context<'_, ViewState>) -> Result<T, Error>,
) -> Result<T, Error> {
    let target = match_target(context, link);
    let followed = follow(context)?;
    if let Some(target) = target {
        arrive(context, target);
    }
    Ok(followed)
}

/// The session has gone to the match that `target` names.
fn arrive(context: &mut Context<'_, ViewState>, target: String) {
    if let Some(results) = context.other_state::<Results>() {
        results.followed = Some(target);
        results.arrived = true;
    }
}

/// The target of the link `link` of the current document, when that is the
/// results of a project search and the link a match's.
fn match_target(context: &mut Context<'_, ViewState>, link: &str) -> Option<String> {
    look(context);
    if !context
        .state_mut()
        .active()
        .id()
        .is_some_and(of_the_search)
    {
        return None;
    }
    let links = context.dispatch("doc.links", json!({})).ok()?;
    let target = links["links"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|found| found["id"] == link)
        .and_then(|found| found["target"].as_str())
        .filter(|target| place(target).is_some());
    target.map(str::to_owned)
}

fn no_result(message: impl Into<String>) -> Error {
    Error::nothing_to_do("view.no_result", message)
}

/// `view.goto target=result`: goes `steps` matches on (back, when
/// negative) from the one last followed or gone to, with `nav.goto`,
/// and returns where that went.
pub(crate) fn step(context: &mut Context<'_, ViewState>, steps: i64) -> Result<Value, Error> {
    look(context);
    let list = context
        .other_state::<Results>()
        .map(|results| results.list.clone());
    let list = list.unwrap_or_else(|| DOCUMENT.to_owned());
    // A narrowed list that was closed gives way to the whole one.
    let (narrowed, links) = match context.dispatch("doc.links", json!({ "path": list })) {
        Ok(links) => (list != DOCUMENT, Ok(links)),
        Err(_) => (
            false,
            context.dispatch("doc.links", json!({ "path": DOCUMENT })),
        ),
    };
    let links = links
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
            (0, _) if narrowed => "no match in the narrowed list".to_owned(),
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
    arrive(context, target);
    Ok(location)
}

/// Takes the `search.*` events that arrived since the last turn: the
/// last one of a project search sets the status line's message.
pub(crate) fn refresh(session: &mut Session) {
    let view = session.state_mut::<ViewState>();
    let id = view.and_then(|view| view.active().id().map(str::to_owned));
    let Some(results) = session.state_mut::<Results>() else {
        return;
    };
    reading(results, id.as_deref());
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
        assert_eq!(
            place("/p/c%23/a%0Ab:12:3"),
            Some(("/p/c#/a\nb".to_owned(), 12, 3))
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
