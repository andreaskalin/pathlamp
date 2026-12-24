//! The implicit links of the markdown document shown (nav 4,
//! `detection-budget`): the client asks `doc.links` once for each
//! document and revision it shows, which starts the detection job
//! (`doc.implicit_links`), and when the job has been collected it lays
//! the document out again with the links woven in.
//!
//! The client keeps this from the session's `doc.finished` events, as
//! [`crate::toc`] keeps its outline from `sym.upgraded`: the event is
//! published on the main thread, in the turn of the loop that collects
//! the job, and that turn ends with a [`refresh`], so the frame of that
//! turn shows the links and nothing has to wake the loop for it. The
//! client must have subscribed by then, so the loop does when it opens
//! its first document ([`subscribe`]).
//!
//! A `sym.finished` in state `done` drops what was asked, so the next
//! [`refresh`] asks again: the index the symbols are verified against
//! is there now. A cancelled or failed index asks nothing.
//!
//! While the link hints show the relayout waits, and is done in the
//! first dispatch after they end.
//!
//! The relayout keeps the top line, the cursor line, the column cursor,
//! the selection and the focused link (a written link keeps its id);
//! the hints end, as they do at every layout. The session's history is
//! not touched. A document
//! shown again (`nav.back`) is shown with the links the session
//! stored, and is not asked for again.

use std::sync::mpsc::Receiver;

use pathlamp_core::command::Event as Published;
use pathlamp_core::{Edition, Session};
use serde_json::json;

use crate::view::ViewState;

/// The command the detection job reports.
const COMMAND: &str = "doc.implicit_links";

/// What the client has asked for, and its subscription.
#[derive(Default)]
pub(crate) struct Implicit {
    /// The document (path) and edition `doc.links` was last asked for.
    asked: Option<(String, Edition)>,
    /// The session's `doc.finished` events, once subscribed.
    events: Option<Receiver<Published>>,
    /// The session's `sym.finished` events, once subscribed.
    indexed: Option<Receiver<Published>>,
    /// The document and edition whose links are found and not yet
    /// laid out, because the hints showed.
    due: Option<(String, Edition)>,
    /// The value of `nav.implicit_links` at the last [`refresh`].
    option: Option<bool>,
}

/// Subscribes the client to the session's `doc.finished` events, once.
pub(crate) fn subscribe(session: &mut Session) {
    if view_of(session).implicit.events.is_some() {
        return;
    }
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("doc.finished");
    view_of(session).implicit.events = Some(events);
    let indexed = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    view_of(session).implicit.indexed = Some(indexed);
}

/// Asks for the links of the markdown document shown when that was not
/// done for its revision, and shows the links of a detection job that
/// finished since the last dispatch.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    // Taken whether or not the document is shown: the job may end while
    // the directory pane has the focus, and is not asked for again.
    let finished = drain(session);
    let implicit = &mut view_of(session).implicit;
    if let Some((path, edition)) = &implicit.asked
        && finished
            .iter()
            .any(|event| ended(event, path, edition.revision))
    {
        implicit.due.clone_from(&implicit.asked);
    }
    if indexed(session) {
        view_of(session).implicit.asked = None;
    }
    option_changed(session);
    let Some((path, edition)) = shown(session) else {
        return;
    };
    if view_of(session).implicit.asked.as_ref() != Some(&(path.clone(), edition)) {
        view_of(session).implicit.asked = Some((path.clone(), edition));
        let _ = session.dispatch("doc.links", json!({}));
    }
    // A job never takes the reader out of the hints: the layout waits.
    let view = view_of(session);
    if view.implicit.due.as_ref() == Some(&(path, edition)) && view.area().hints.is_none() {
        view.implicit.due = None;
        crate::view::reweave(session);
    }
}

/// Follows `nav.implicit_links`: when it changed since the last
/// [`refresh`], the links are asked for again (turned on starts the
/// detection job) and the document is laid out again with the links
/// the session now gives it (none when turned off). Nothing is laid
/// out while the area does not show the session's current document.
fn option_changed(session: &mut Session) {
    let on = session
        .dispatch("config.get", json!({ "name": "nav.implicit_links" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(true);
    let previous = view_of(session).implicit.option.replace(on);
    if previous.is_some_and(|previous| previous != on) {
        let implicit = &mut view_of(session).implicit;
        implicit.asked = None;
        implicit.due = None;
        // Not shown (the directory pane has focus, P29): the area keeps
        // its file, and the next turn that shows the document lays it out.
        if shown(session).is_some() {
            crate::view::reweave(session);
        }
    }
}

/// The path and edition of the markdown document the area shows, if
/// it is the session's current one.
fn shown(session: &mut Session) -> Option<(String, Edition)> {
    let edition = session.current_edition()?;
    let current = session.current_plain()?;
    let (id, path) = (current.id.clone(), current.path.clone());
    let markdown = serde_json::to_value(current.kind).is_ok_and(|kind| kind == "markdown");
    let area = view_of(session).area();
    area_shows(markdown, area.id(), area.edition(), &id, edition).then_some((path, edition))
}

/// Whether the area, which shows the document `area_id` as of
/// `area_edition`, shows the markdown document `id` in `edition`.
fn area_shows<E: PartialEq>(
    markdown: bool,
    area_id: Option<&str>,
    area_edition: Option<E>,
    id: &str,
    edition: E,
) -> bool {
    markdown && area_id == Some(id) && area_edition == Some(edition)
}

/// Whether an index job finished in state `done` since the last
/// dispatch: the links are asked for again, and the command starts the
/// detection once more only if the index is not the one they were
/// verified against.
/// (Replacing it by `true` asks every turn, which `first_ask` turns
/// into nothing: an equivalent mutant, accepted.)
fn indexed(session: &mut Session) -> bool {
    let events: Vec<Published> = view_of(session)
        .implicit
        .indexed
        .iter()
        .flat_map(Receiver::try_iter)
        .collect();
    any_done(&events)
}

/// Whether one of the `sym.finished` events says an index is done.
fn any_done(events: &[Published]) -> bool {
    events.iter().any(|event| event.data["state"] == "done")
}

fn drain(session: &mut Session) -> Vec<Published> {
    view_of(session)
        .implicit
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .collect()
}

/// Whether `event` says the detection of the document at `path` as of
/// `revision` is done.
fn ended(event: &Published, path: &str, revision: u64) -> bool {
    event.data["command"] == COMMAND
        && event.data["state"] == "done"
        && event.data["result"]["path"] == path
        && event.data["result"]["revision"] == revision
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn indexed_in(state: &str) -> Published {
        Published {
            name: "sym.finished".into(),
            seq: 1,
            data: serde_json::json!({"command": "sym.index", "state": state}),
        }
    }

    #[test]
    fn only_an_index_that_is_done_asks_again_and_two_ask_once() {
        assert!(!any_done(&[]));
        assert!(!any_done(&[indexed_in("cancelled"), indexed_in("error")]));
        assert!(any_done(&[indexed_in("done")]));
        assert!(any_done(&[indexed_in("done"), indexed_in("done")]));
        assert!(any_done(&[indexed_in("cancelled"), indexed_in("done")]));
    }

    fn finished(data: serde_json::Value) -> Published {
        Published {
            name: "doc.finished".into(),
            seq: 1,
            data,
        }
    }

    fn event(command: &str, state: &str, path: &str, revision: u64) -> Published {
        finished(json!({
            "command": command,
            "state": state,
            "result": {"path": path, "revision": revision},
        }))
    }

    #[test]
    fn the_detection_of_that_document_and_revision_that_is_done_ends() {
        assert!(ended(&event(COMMAND, "done", "/p/a.md", 3), "/p/a.md", 3));
    }

    #[test]
    fn another_command_another_state_another_path_or_another_revision_does_not_end() {
        let path = "/p/a.md";
        assert!(!ended(&event("doc.links", "done", path, 3), path, 3));
        assert!(!ended(&event(COMMAND, "cancelled", path, 3), path, 3));
        assert!(!ended(&event(COMMAND, "error", path, 3), path, 3));
        assert!(!ended(&event(COMMAND, "done", "/p/b.md", 3), path, 3));
        assert!(!ended(&event(COMMAND, "done", path, 4), path, 3));
    }

    #[test]
    fn an_event_without_data_does_not_end() {
        assert!(!ended(&finished(json!({})), "/p/a.md", 3));
    }

    #[test]
    fn only_a_markdown_document_the_area_shows_at_that_revision_is_shown() {
        assert!(area_shows(true, Some("d1"), Some(2), "d1", 2));
        assert!(!area_shows(false, Some("d1"), Some(2), "d1", 2));
        assert!(!area_shows(true, Some("d0"), Some(2), "d1", 2));
        assert!(!area_shows(true, None, Some(2), "d1", 2));
        assert!(!area_shows(true, Some("d1"), Some(1), "d1", 2));
        assert!(!area_shows(true, Some("d1"), None, "d1", 2));
    }
}
