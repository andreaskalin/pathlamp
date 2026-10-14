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

/// What a key asked while the project was not indexed, noted to be
/// asked again when the `sym.index` job it waits for is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    /// `sym.definition` or `sym.references`.
    pub(crate) command: String,
    /// The name the answer was for.
    pub(crate) name: String,
    /// The path of the document the reader was in when the key was pressed.
    pub(crate) document: String,
    /// The session's location right after the answer: path and line.
    pub(crate) at: (String, usize),
    /// The `sym.index` job the answer waits for.
    pub(crate) job: String,
}

/// What the end of the recorded job asks of the client.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Due {
    /// The job is done: ask again, if the session is still at `at`.
    Reask(Asked),
    /// The job failed: show its message.
    Failed(String),
}

/// The `sym.index` jobs known to be running, and the client's
/// subscription to the events that say so.
#[derive(Default)]
pub(crate) struct Indexing {
    jobs: BTreeSet<String>,
    asked: Option<Asked>,
    due: Option<Due>,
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

    /// Notes `asked`, in place of the one before.
    pub(crate) fn note(&mut self, asked: Asked) {
        let _ = asked;
    }

    /// The reader acted: nothing is asked again.
    pub(crate) fn forget(&mut self) {}

    /// Whether an answer is noted.
    pub(crate) fn is_noted(&self) -> bool {
        self.asked.is_some()
    }

    /// What the end of the noted job asks of the client, once.
    pub(crate) fn due(&mut self) -> Option<Due> {
        self.due.take()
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asked(job: &str) -> Asked {
        Asked {
            command: "sym.definition".into(),
            name: "helper".into(),
            document: "/p/main.rs".into(),
            at: ("/p/main.rs".into(), 1),
            job: job.into(),
        }
    }

    fn finished(job: &str, state: &str) -> Published {
        Published {
            name: "sym.finished".into(),
            seq: 1,
            data: json!({"job": job, "command": "sym.index", "state": state}),
        }
    }

    #[test]
    fn an_answer_is_noted_and_a_later_one_replaces_it() {
        let mut indexing = Indexing::default();
        assert!(!indexing.is_noted());
        indexing.note(asked("job-1"));
        assert!(indexing.is_noted());
        indexing.note(asked("job-2"));
        indexing.take(&finished("job-1", "done"));
        assert_eq!(indexing.due(), None);
        indexing.take(&finished("job-2", "done"));
        assert_eq!(indexing.due(), Some(Due::Reask(asked("job-2"))));
    }

    #[test]
    fn a_key_or_a_gesture_drops_the_note() {
        let mut indexing = Indexing::default();
        indexing.note(asked("job-1"));
        assert!(indexing.is_noted());
        indexing.forget();
        assert!(!indexing.is_noted());
        indexing.take(&finished("job-1", "done"));
        assert_eq!(indexing.due(), None);
    }

    #[test]
    fn a_cancelled_job_drops_the_note_and_asks_nothing() {
        let mut indexing = Indexing::default();
        indexing.note(asked("job-1"));
        indexing.take(&finished("job-1", "cancelled"));
        assert!(!indexing.is_noted());
        assert_eq!(indexing.due(), None);
    }

    #[test]
    fn a_failed_job_drops_the_note_and_hands_over_its_message() {
        let mut indexing = Indexing::default();
        indexing.note(asked("job-1"));
        let mut event = finished("job-1", "error");
        event.data["error"] = json!({"code": 1000, "message": "the index broke"});
        indexing.take(&event);
        assert!(!indexing.is_noted());
        assert_eq!(indexing.due(), Some(Due::Failed("the index broke".into())));
    }

    #[test]
    fn another_job_finishing_changes_nothing() {
        let mut indexing = Indexing::default();
        indexing.note(asked("job-1"));
        indexing.take(&finished("job-9", "done"));
        indexing.take(&finished("job-9", "cancelled"));
        assert!(indexing.is_noted());
        assert_eq!(indexing.due(), None);
    }

    #[test]
    fn the_done_job_is_asked_again_once_and_nothing_stays_noted() {
        let mut indexing = Indexing::default();
        indexing.note(asked("job-1"));
        indexing.take(&finished("job-1", "done"));
        assert!(!indexing.is_noted());
        assert_eq!(indexing.due(), Some(Due::Reask(asked("job-1"))));
        assert_eq!(indexing.due(), None);
        indexing.take(&finished("job-1", "done"));
        assert_eq!(indexing.due(), None);
    }
}
