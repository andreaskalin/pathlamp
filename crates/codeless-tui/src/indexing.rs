//! Whether the session is indexing: the status line says `indexing…`
//! while a `sym.index` job runs, so a reader who asked for a
//! definition knows the answer is not whole yet.
//!
//! The client keeps this from the session's `sym.*` events alone, as
//! [`crate::tokens`] keeps its spans: a job is indexing from its first
//! `sym.progressed` until its `sym.finished`, whatever state it
//! finishes in. The worker publishes `sym.progressed` every fifty
//! files and nothing on the bus says a job started, so a project of
//! fewer files is indexed without the word ever showing.
//!
//! **Waking the loop.** `sym.progressed` is published on the worker's
//! thread: [`listen`] posts the loop an event for each, as
//! [`crate::tokens::listen`] does for a chunk. `sym.finished` is
//! published by the loop itself when it collects the job.

use std::collections::BTreeSet;
use std::sync::mpsc::Receiver;
use std::thread;

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_core::runtime::Event;

use crate::EventLoop;
use crate::view::ViewState;

/// The `sym.index` jobs known to be running, and the client's
/// subscription to the events that say so.
#[derive(Default)]
pub(crate) struct Indexing {
    jobs: BTreeSet<String>,
    /// The session's `sym.*` events, once subscribed.
    events: Option<Receiver<Published>>,
    /// Whether [`listen`] has started its thread.
    listening: bool,
}

impl Indexing {
    /// Whether a job is indexing, as far as the events have said.
    pub(crate) fn running(&self) -> bool {
        !self.jobs.is_empty()
    }

    fn take(&mut self, event: &Published) {
        let Some(job) = event.data["job"].as_str() else {
            return;
        };
        match event.name.as_str() {
            "sym.progressed" => {
                self.jobs.insert(job.to_owned());
            }
            "sym.finished" => {
                self.jobs.remove(job);
            }
            _ => {}
        }
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (codeless_tui::register)")
}

/// Subscribes the client to the session's `sym.*` events, once. The
/// queue has no bound: [`refresh`] empties it after every dispatch.
fn subscribe(session: &mut Session) {
    if view_of(session).indexing.events.is_some() {
        return;
    }
    let events = session.registry().bus().subscribe_in_process("sym.*");
    view_of(session).indexing.events = Some(events);
}

/// Takes the events that arrived since the last dispatch.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    let indexing = &mut view_of(session).indexing;
    let arrived: Vec<Published> = indexing
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .collect();
    for event in &arrived {
        indexing.take(event);
    }
}

/// Has every `sym.progressed` the session publishes wake `event_loop`,
/// which then [`refresh`]es; once per loop. The thread ends with the
/// loop or the session, whichever goes first.
pub(crate) fn listen(event_loop: &mut EventLoop) {
    let sender = event_loop.sender();
    let session = event_loop.session_mut();
    if std::mem::replace(&mut view_of(session).indexing.listening, true) {
        return;
    }
    // The client's own subscription comes first: an event is in its
    // queue before the loop is woken for it.
    subscribe(session);
    let progress = session.registry().bus().subscribe("sym.progressed");
    thread::spawn(move || {
        for _ in progress {
            if sender.send(Event::JobFinished).is_err() {
                return;
            }
        }
    });
}
