//! Whether the session is indexing: the status line says `indexing…`
//! while a `sym.index` job runs, so a reader who asked for a
//! definition knows the answer is not whole yet.
//!
//! The client keeps this from the session's `sym.*` events alone, as
//! [`crate::window_tests::oracle::tokens`] keeps its spans: a job is indexing from its first
//! `sym.progressed` until its `sym.finished`, whatever state it
//! finishes in. The worker publishes `sym.progressed` every fifty
//! files and nothing on the bus says a job started, so a project of
//! fewer files is indexed without the word ever showing.
//!
//! **Waking the loop.** `sym.progressed` is published on the worker's
//! thread: [`listen`] posts the loop an event for each, as
//! [`crate::window_tests::oracle::tokens::listen`] does for a chunk. `sym.finished` is
//! published by the loop itself when it collects the job.

use std::collections::BTreeSet;
use std::sync::mpsc::Receiver;
use std::thread;

use pathlamp_core::command::Event as Published;
use pathlamp_core::runtime::Event;
use pathlamp_core::{Ran, Session};
use serde_json::{Value, json};

use crate::window_tests::oracle::EventLoop;
use crate::window_tests::oracle::view::ViewState;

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
        self.asked = Some(asked);
    }

    /// The reader acted: nothing is asked again.
    pub(crate) fn forget(&mut self) {
        self.asked = None;
    }

    /// Whether an answer is noted.
    #[cfg(test)]
    pub(crate) fn is_noted(&self) -> bool {
        self.asked.is_some()
    }

    /// What the end of the noted job asks of the client, once.
    pub(crate) fn due(&mut self) -> Option<Due> {
        self.due.take()
    }

    /// The noted job ended: done asks again, cancelled and failed end
    /// the wait.
    fn ended(&mut self, job: &str, event: &Published) {
        if self.asked.as_ref().is_none_or(|asked| asked.job != job) {
            return;
        }
        let asked = self.asked.take().expect("checked above");
        match event.data["state"].as_str() {
            Some("done") => self.due = Some(Due::Reask(asked)),
            Some("error") => {
                let message = event.data["error"]["message"]
                    .as_str()
                    .unwrap_or("the index could not be built");
                self.due = Some(Due::Failed(message.to_owned()));
            }
            _ => {}
        }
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
                self.ended(job, event);
            }
            _ => {}
        }
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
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

/// The answers a key's commands gave: the key is the reader acting, so
/// what was noted goes; and an answer of `sym.definition` or
/// `sym.references` that is not complete is noted, with the index job
/// it waits for. `document` is the id of the document the view showed
/// when the key was pressed.
pub(crate) fn keys_ran(session: &mut Session, ran: &[Ran], document: Option<String>) {
    view_of(session).indexing.forget();
    let Some((command, Ok(result))) = ran.last() else {
        return;
    };
    let Some((command, name)) = noted_answer(command, result) else {
        return;
    };
    let Some(document) = document else {
        return;
    };
    let Some(at) = place(session) else {
        return;
    };
    let Ok(jobs) = session.dispatch("job.list", json!({})) else {
        return;
    };
    let Some(job) = awaited_job(&jobs) else {
        return;
    };
    let asked = Asked {
        command: command.to_owned(),
        name: name.to_owned(),
        document,
        at,
        job: job.to_owned(),
    };
    view_of(session).indexing.note(asked);
}

/// The command word and the name of an answer worth noting: one of
/// `sym.definition` or `sym.references` that is not complete.
fn noted_answer<'a>(command: &'a str, result: &'a Value) -> Option<(&'a str, &'a str)> {
    let word = command.split_whitespace().next()?;
    if !matches!(word, "sym.definition" | "sym.references") || result["complete"] != false {
        return None;
    }
    Some((word, result["name"].as_str()?))
}

/// The job a noted answer waits for, from the result of `job.list`.
/// Oldest first: the job a session runs now is the last. One that
/// finished already has its event waiting in the queue.
fn awaited_job(jobs: &Value) -> Option<&str> {
    let job = jobs["jobs"].as_array().into_iter().flatten().rfind(|job| {
        job["command"] == "sym.index" && matches!(job["state"].as_str(), Some("running" | "done"))
    })?;
    job["job"].as_str()
}

/// The path and line of the session's location.
fn place(session: &Session) -> Option<(String, usize)> {
    let location = session.current_location()?;
    Some((location.path.clone(), location.pos.line))
}

/// Asks again what the reader asked while the project was not
/// indexed, when its job has ended: see the story. Called first in a
/// dispatch, so that the frame shows the answer. A failed job shows
/// its message; a session moved elsewhere meanwhile asks nothing.
pub(crate) fn reask(session: &mut Session) {
    refresh(session);
    let Some(due) = view_of(session).indexing.due() else {
        return;
    };
    let asked = match due {
        Due::Failed(message) => {
            view_of(session).set_message(Some(message));
            return;
        }
        Due::Reask(asked) => asked,
    };
    if place(session).as_ref() != Some(&asked.at) {
        return;
    }
    let params = json!({"name": asked.name, "path": asked.document});
    let message = match session.dispatch(&asked.command, params) {
        Err(error) => Some(error.message().to_owned()),
        Ok(result) => {
            let links = session
                .current_document()
                .map_or(0, |document| document.links().count());
            told(&asked.command, &result, links)
        }
    };
    if let Some(message) = message {
        view_of(session).set_message(Some(message));
    }
}

/// What the status line says of the answer that came with the index:
/// nothing while the answer is still not complete. `links` is the
/// count of the links of the document the answer rebuilt.
fn told(command: &str, result: &Value, links: usize) -> Option<String> {
    if result["complete"] != true {
        return None;
    }
    Some(say(command, result, links))
}

fn say(command: &str, result: &Value, links: usize) -> String {
    if command == "sym.references" {
        return match links {
            0 => "indexed: no references".to_owned(),
            1 => "indexed: 1 reference".to_owned(),
            n => format!("indexed: {n} references"),
        };
    }
    if result["followed"] == true {
        return "indexed: no other definition".to_owned();
    }
    match result["candidates"].as_array().map_or(0, Vec::len) {
        1 => "indexed: 1 definition".to_owned(),
        n => format!("indexed: {n} definitions"),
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
