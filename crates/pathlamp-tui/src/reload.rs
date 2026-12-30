//! What the viewer says of a reload (markdown 5): the status line tells
//! that the document shown was read again, and how the place was found
//! when that was not by its text.
//!
//! The client keeps this from the session's `doc.reloaded` events, as
//! [`crate::implicit`] keeps its links from `doc.finished`: the event is
//! published in the turn of the loop that runs `doc.reload`, and that
//! turn ends with a [`refresh`]. The view itself needs no event: the
//! reload moved the current location, which raised the generation, and
//! [`crate::view::follow`] shows the document at it.
//!
//! The session finds the place again in stages (`pathlamp_nav::Stage`)
//! and says which found the current location in the event's `stage`:
//! `exact` and `text` need no word, `heading` and `line` are told, for
//! the cursor may have moved. An event without a stage says only
//! `reloaded`.
//!
//! An automatic reload (the watcher's, a command posted with no reply)
//! of a file where no line differs says nothing: the status line does
//! not claim a change that did not happen. The reload key and a
//! command someone waits for still say `reloaded`.
//!
//! Nor does the exchange of a large file's text for the document that its job
//! has parsed: nothing was read again, though it is published as a reload. A
//! large file that is read again is told of when its job has ended and the
//! new text is there, by the same rules: automatic is one that nobody asked
//! for, of all the reloads that were made as one.
//!
//! A reload of a file that is gone fails (`1001`) and publishes nothing:
//! the document stays and nothing is said, for it would flash on every
//! atomic save the watcher's debounce did not cover. When the file has
//! become a named pipe, a socket or a device, which is not read, the
//! status line says so, once. When another program holds the file and does
//! not give it back, the status line says so after every such reload, for
//! each has waited for it. A reload of a
//! document that is not the one shown says nothing either, but the open
//! history pane lists the lines its entries have now.
//!
//! A markdown file that the parser failed on is shown as text, and the
//! status line says so instead ([`PARSE_FAILED`]), at every revision.

use std::sync::mpsc::Receiver;

use crate::view::ViewState;
use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;

/// What is said of a document with `parse_failed`, here and by the
/// program where it prints one.
pub const PARSE_FAILED: &str = "shown as text: the markdown parser failed on this file";

/// The session's `doc.reloaded` events, once subscribed.
#[derive(Default)]
pub(crate) struct Reload {
    events: Option<Receiver<Published>>,
    /// The path and reason of the watch failure already told.
    told: Option<(String, String)>,
    /// The path and revision already told that the parser failed on.
    failed: Option<(String, u64)>,
    /// The path and refusal already told of a file that has become a
    /// pipe, a socket or a device.
    refused: Option<(String, String)>,
}

/// Marks that the command about to run was not asked for by a reader.
pub(crate) fn automatic(session: &mut Session) {
    session.set_unasked();
}

/// Subscribes the client to the session's `doc.reloaded` events, once.
pub(crate) fn subscribe(session: &mut Session) {
    if view_of(session).reload.events.is_some() {
        return;
    }
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    view_of(session).reload.events = Some(events);
}

/// Sets the status line's message when the current document was
/// reloaded since the last dispatch.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    let events: Vec<Published> = view_of(session)
        .reload
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .collect();
    let automatic = session.take_unasked();
    if !events.is_empty()
        && view_of(session).panes.is_open(crate::history::NAME)
        && let Ok(list) = session.dispatch("nav.history", serde_json::json!({}))
    {
        view_of(session).history.relist(&list);
    }
    let path = session.current_plain().map(|d| d.path.clone());
    let leased = session.take_leased_reload(path.as_deref());
    let unread = session.take_unread_again(path.as_deref());
    let Some(path) = path else {
        return;
    };
    if leased.is_some() {
        view_of(session).set_message(leased);
        return;
    }
    let reloaded = |event: &&Published| {
        let revision = event.data["revision"].as_u64().unwrap_or_default();
        event.data["path"] == path
            && !pathlamp_core::was_exchanged(session.registry(), &path, revision)
    };
    let Some(event) = events.iter().rfind(reloaded) else {
        if automatic || unread {
            refused(session, path);
        }
        return;
    };
    view_of(session).reload.refused = None;
    // One that a job made was asked for, or not, when the job began.
    let revision = event.data["revision"].as_u64().unwrap_or_default();
    let unasked = pathlamp_core::was_unasked(session.registry(), &path, revision);
    if !quiet(&event.data, unasked.unwrap_or(automatic)) || session.is_pipe(&path) {
        view_of(session).set_message(Some(message(&event.data)));
    }
    if unread {
        refused(session, path);
    }
}

/// Tells, once, that the file of the document shown, at `path`, has
/// become a pipe, a socket or a device, for which its reload failed.
fn refused(session: &mut Session, path: String) {
    let now = session.file_refusal(&path).map(|why| (path, why));
    if view_of(session).reload.refused == now {
        return;
    }
    if let Some((_, why)) = &now {
        view_of(session).set_message(Some(why.clone()));
    }
    view_of(session).reload.refused = now;
}

/// Tells, once, that the document shown is not watched for changes,
/// and why. Not again while the same reason holds for the same file,
/// however often the session tries to watch it; what is shown stays
/// until the next key replaces it, as any message does.
pub(crate) fn unwatched(session: &mut Session) {
    let now = session.current_plain().and_then(|document| {
        let path = document.path.clone();
        let reason = session.watch_failure(&path)?.to_owned();
        Some((path, reason))
    });
    if view_of(session).reload.told == now {
        return;
    }
    if let Some((_, reason)) = &now {
        view_of(session).set_message(Some(format!("not watched: {reason}")));
    }
    view_of(session).reload.told = now;
}

/// Tells, once for each revision, that the document shown is markdown the
/// parser failed on; again when it is shown again after another, and once
/// there is no prompt open.
pub(crate) fn parse_failed(session: &mut Session) {
    let shown = session.current_plain();
    let now = shown
        .filter(|document| document.parse_failed)
        .map(|document| (document.path.clone(), document.revision));
    if view_of(session).reload.failed == now
        // The key that ends a prompt clears what was said under it.
        || now.is_some() && crate::prompt::is_open(session)
    {
        return;
    }
    let said = Some(PARSE_FAILED.to_owned());
    if now.is_some() {
        view_of(session).set_message(said);
    } else {
        view_of(session).take_back(said);
    }
    view_of(session).reload.failed = now;
}

/// The status line's message for a `doc.reloaded` event's data.
fn message(data: &serde_json::Value) -> String {
    match data["stage"].as_str() {
        Some(how @ ("heading" | "line")) => format!("reloaded; place found by {how}"),
        _ => "reloaded".to_owned(),
    }
}

/// Whether a `doc.reloaded` event is not worth a word: the reload was
/// automatic and no line differs. Standard input is not told apart (nor is
/// a pipe, by the caller), as its reloads never name a line.
fn quiet(data: &serde_json::Value, automatic: bool) -> bool {
    automatic && data["path"] != "-" && data.get("line").is_none()
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_stage_in_the_event_is_what_the_message_says() {
        let said = |data: serde_json::Value| message(&data);
        assert_eq!(said(json!({"stage": "exact"})), "reloaded");
        assert_eq!(said(json!({"stage": "text"})), "reloaded");
        assert_eq!(
            said(json!({"stage": "heading"})),
            "reloaded; place found by heading"
        );
        assert_eq!(
            said(json!({"stage": "line"})),
            "reloaded; place found by line"
        );
    }

    #[test]
    fn only_an_automatic_reload_without_a_line_is_quiet() {
        let unchanged = json!({"path": "/a.md", "revision": 2});
        let changed = json!({"path": "/a.md", "revision": 2, "line": 4});
        let stream = json!({"path": "-", "revision": 2});
        assert!(quiet(&unchanged, true));
        assert!(!quiet(&unchanged, false));
        assert!(!quiet(&changed, true));
        assert!(!quiet(&stream, true));
    }

    #[test]
    fn an_event_without_a_stage_says_reloaded() {
        assert_eq!(
            message(&json!({"path": "/a.md", "revision": 2})),
            "reloaded"
        );
    }
}
