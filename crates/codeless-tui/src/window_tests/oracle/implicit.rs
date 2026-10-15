//! The implicit links of the markdown document shown (nav 4,
//! `detection-budget`): the client asks `doc.links` once for each
//! document and revision it shows, which starts the detection job
//! (`doc.implicit_links`), and when the job has been collected it lays
//! the document out again with the links woven in.
//!
//! The client keeps this from the session's `doc.finished` events, as
//! [`crate::window_tests::oracle::toc`] keeps its outline from `sym.upgraded`: the event is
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

use codeless_core::Session;
use codeless_core::command::Event as Published;
use serde_json::json;

use crate::window_tests::oracle::view::ViewState;

/// The command the detection job reports.
const COMMAND: &str = "doc.implicit_links";

/// What the client has asked for, and its subscription.
#[derive(Default)]
pub(crate) struct Implicit {
    /// The document (path) and revision `doc.links` was last asked for.
    asked: Option<(String, u64)>,
    /// The session's `doc.finished` events, once subscribed.
    events: Option<Receiver<Published>>,
    /// The session's `sym.finished` events, once subscribed.
    indexed: Option<Receiver<Published>>,
    /// The document and revision whose links are found and not yet
    /// laid out, because the hints showed.
    due: Option<(String, u64)>,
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
    if indexed(session) {
        view_of(session).implicit.asked = None;
    }
    let Some((path, revision)) = shown(session) else {
        drain(session);
        return;
    };
    let finished = drain(session)
        .iter()
        .any(|event| ended(event, &path, revision));
    if view_of(session).implicit.asked.as_ref() != Some(&(path.clone(), revision)) {
        view_of(session).implicit.asked = Some((path.clone(), revision));
        let _ = session.dispatch("doc.links", json!({}));
    }
    if finished {
        view_of(session).implicit.due = Some((path.clone(), revision));
    }
    // A job never takes the reader out of the hints: the layout waits.
    let view = view_of(session);
    if view.implicit.due.as_ref() == Some(&(path, revision)) && view.area().hints.is_none() {
        view.implicit.due = None;
        crate::window_tests::oracle::view::reweave(session);
    }
}

/// The path and revision of the markdown document the area shows, if
/// it is the session's current one.
fn shown(session: &mut Session) -> Option<(String, u64)> {
    let current = session.current_document()?;
    let (id, path, revision) = (current.id.clone(), current.path.clone(), current.revision);
    let markdown = serde_json::to_value(current.kind).is_ok_and(|kind| kind == "markdown");
    drop(current);
    let area = view_of(session).area();
    area_shows(markdown, area.id(), area.revision(), &id, revision).then_some((path, revision))
}

/// Whether the area, which shows the document `area_id` as of
/// `area_revision`, shows the markdown document `id` as of `revision`.
fn area_shows(
    markdown: bool,
    area_id: Option<&str>,
    area_revision: Option<u64>,
    id: &str,
    revision: u64,
) -> bool {
    markdown && area_id == Some(id) && area_revision == Some(revision)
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
        .expect("the session has the view extension (codeless_tui::register)")
}
