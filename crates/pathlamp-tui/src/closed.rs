//! What the view remembers of the history when `doc.close` takes entries
//! out of it.
//!
//! The entries of a document that cannot be opened again leave the
//! history with it (P103), so those after them get other numbers, and
//! this is no move: the place left for the directory pane or the help
//! ([`crate::away`]) is of the same entry still, and the search after it
//! is a search ([`crate::search_mode`]). The open history pane lists what
//! is left ([`crate::history`]), and the place the open command prompt
//! or finder goes back to is of the same entry still ([`crate::prompt`]). The client keeps this from the
//! session's `doc.closed` events, as [`crate::reload`] does its own.

use std::sync::mpsc::Receiver;

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use serde_json::json;

use crate::view::view_state;

/// The session's `doc.closed` events, once subscribed.
#[derive(Default)]
pub(crate) struct Closed {
    events: Option<Receiver<Published>>,
}

/// Subscribes the client to the session's `doc.closed` events, once.
pub(crate) fn subscribe(session: &mut Session) {
    if view_state(session).closed.events.is_some() {
        return;
    }
    let events = session.registry().bus().subscribe_in_process("doc.closed");
    view_state(session).closed.events = Some(events);
}

/// Numbers the entries the view remembers anew when a document was closed
/// that may have left the history. Called before the view follows.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    let generation = session.generation();
    let view = view_state(session);
    let events = view.closed.events.iter().flat_map(Receiver::try_iter);
    // A file or a directory, which keeps its entries, is named by its
    // absolute path; the rest by a name of another form.
    let left = events
        .filter(|event| {
            let path = event.data["path"].as_str();
            path.is_some_and(|path| !std::path::Path::new(path).is_absolute())
        })
        .count();
    if left == 0 {
        return;
    }
    let moved = view.shown != Some(generation);
    let Ok(list) = session.dispatch("nav.history", json!({})) else {
        return;
    };
    crate::prompt::renumber_origin(session, &list);
    let view = view_state(session);
    if view.panes.is_open(crate::history::NAME) {
        view.history.load(Some(&list));
    }
    view.away.renumber(&list);
    view.search.renumber((!moved).then_some(&list));
}
