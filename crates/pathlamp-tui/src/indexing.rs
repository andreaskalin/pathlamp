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

use pathlamp_core::command::{Error, Event as Published};
use pathlamp_core::jobs::State;
use pathlamp_core::runtime::Event;
use pathlamp_core::{Ran, Session};
use serde_json::{Value, json};

use crate::EventLoop;
use crate::view::ViewState;

/// What a key asked while the answer was not complete, noted to be
/// asked again when a job it waits for is done: the `sym.index` job,
/// and the job of a provider whose answer comes later.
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
    /// The jobs the answer waits for, each until it ends.
    pub(crate) jobs: Vec<String>,
    /// Whether the answer found anything: a `sym.not_found` did not.
    pub(crate) found: bool,
    /// Whether the answer's one candidate was jumped to.
    pub(crate) followed: bool,
}

/// What the end of the recorded job asks of the client.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Due {
    /// The index job is done: ask again, if the session is still at
    /// `at`.
    Reask(Asked),
    /// A later job is done: ask again, as for the index, and say
    /// whose answer came.
    Upgrade(Asked),
    /// A later job is done for an answer that was jumped to: say what
    /// came, and jump nowhere.
    Tell(String),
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
    /// What a test runs in [`keys_ran`] just before the session is
    /// asked about the jobs: see [`before_job_lookup`].
    before_job_lookup: Option<Box<dyn FnMut() + Send>>,
}

/// A test seam, not part of the command API: `hook` runs on the loop's
/// thread in every key's [`keys_ran`] that noted an incomplete answer,
/// just before the session is asked which job to wait for. A test
/// waits there until the index job's worker has ended, which makes the
/// job end before the key's own bookkeeping, as it does on a slow or
/// busy machine.
#[doc(hidden)]
pub fn before_job_lookup(session: &mut Session, hook: Box<dyn FnMut() + Send>) {
    view_of(session).indexing.before_job_lookup = Some(hook);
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

    /// A job the noted answer waits for ended: done asks again,
    /// cancelled and failed end the wait for it. A later job that
    /// ended with its provider failed asks nothing: the answer stands.
    fn ended(&mut self, job: &str, event: &Published) {
        let Some(asked) = self
            .asked
            .as_mut()
            .filter(|asked| asked.jobs.iter().any(|awaited| awaited == job))
        else {
            return;
        };
        let waited = asked.clone();
        asked.jobs.retain(|awaited| awaited != job);
        let later = event.data["command"] != "sym.index";
        let result = &event.data["result"];
        let due = match event.data["state"].as_str() {
            Some("done") if later && result.get("failed").is_some() => None,
            Some("done") if later && asked.followed => {
                Some(Due::Tell(upgraded(&asked.command, result, 0)))
            }
            Some("done") if later => Some(Due::Upgrade(waited)),
            Some("done") => Some(Due::Reask(waited)),
            Some("error") => {
                let message = event.data["error"]["message"]
                    .as_str()
                    .unwrap_or("the index could not be built");
                Some(Due::Failed(message.to_owned()))
            }
            _ => None,
        };
        if asked.jobs.is_empty() {
            self.asked = None;
        }
        if due.is_some() {
            self.due = due;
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
/// `sym.references` that is not complete, `sym.not_found` included, is
/// noted, with the jobs it waits for: the index job, and the later job
/// the answer names. `document` is the id of the document the view showed
/// when the key was pressed.
pub(crate) fn keys_ran(session: &mut Session, ran: &[Ran], document: Option<String>) {
    view_of(session).indexing.forget();
    let Some((command, result)) = ran.last() else {
        return;
    };
    let Some(noted) = noted_answer(command, result) else {
        return;
    };
    let Some(document) = document else {
        return;
    };
    let Some(at) = place(session) else {
        return;
    };
    if let Some(hook) = &mut view_of(session).indexing.before_job_lookup {
        hook();
    }
    let jobs: Vec<String> = awaited_job(&session.jobs_as_known())
        .into_iter()
        .chain(noted.job.map(str::to_owned))
        .collect();
    if jobs.is_empty() {
        return;
    }
    let asked = Asked {
        command: noted.command.to_owned(),
        name: noted.name.to_owned(),
        document,
        at,
        jobs,
        found: noted.found,
        followed: noted.followed,
    };
    view_of(session).indexing.note(asked);
}

/// What [`noted_answer`] takes from an answer.
#[derive(Debug, PartialEq, Eq)]
struct Noted<'a> {
    /// The command word.
    command: &'a str,
    name: &'a str,
    /// Whether anything was found.
    found: bool,
    /// Whether the one candidate was jumped to.
    followed: bool,
    /// The later job the answer names.
    job: Option<&'a str>,
}

/// What to note of an answer worth noting: one of `sym.definition` or
/// `sym.references` that is not complete, a result or a
/// `sym.not_found` error.
fn noted_answer<'a>(command: &'a str, result: &'a Result<Value, Error>) -> Option<Noted<'a>> {
    let word = command.split_whitespace().next()?;
    if !matches!(word, "sym.definition" | "sym.references") {
        return None;
    }
    let (complete, name, found, followed, job) = match result {
        Ok(result) => (
            &result["complete"],
            &result["name"],
            true,
            result["followed"] == true,
            result.get("job"),
        ),
        Err(error) if error.kind() == "sym.not_found" => (
            error.data("complete")?,
            error.data("name")?,
            false,
            false,
            error.data("job"),
        ),
        Err(_) => return None,
    };
    if complete != false {
        return None;
    }
    Some(Noted {
        command: word,
        name: name.as_str()?,
        found,
        followed,
        job: job.and_then(Value::as_str),
    })
}

/// The job a noted answer waits for, from the known jobs. Oldest
/// first: the job a session runs now is the last. One that finished
/// already, and was not collected, shows as running; its event reaches
/// the loop later than the key.
fn awaited_job(jobs: &[(String, String, State)]) -> Option<String> {
    jobs.iter()
        .rfind(|(_, command, state)| {
            command == "sym.index" && matches!(state, State::Running | State::Done)
        })
        .map(|(job, _, _)| job.clone())
}

/// The path and line of the session's location.
fn place(session: &Session) -> Option<(String, usize)> {
    let location = session.current_location()?;
    Some((location.path.clone(), location.pos.line))
}

/// Asks again what the reader asked while the answer was not
/// complete, when a job it waits for has ended: see the stories.
/// Called first in a dispatch, so that the frame shows the answer. A
/// failed job shows its message; a session moved elsewhere meanwhile
/// asks nothing. A wait for another job goes on from where the answer
/// asked again put the reader.
pub(crate) fn reask(session: &mut Session) {
    refresh(session);
    let Some(due) = view_of(session).indexing.due() else {
        return;
    };
    let (asked, upgrade) = match due {
        Due::Failed(message) | Due::Tell(message) => {
            view_of(session).set_message(Some(message));
            return;
        }
        Due::Reask(asked) => (asked, false),
        Due::Upgrade(asked) => (asked, true),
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
            if let (Some(at), Some(noted)) = (place(session), &mut view_of(session).indexing.asked)
            {
                noted.at = at;
                noted.followed = result["followed"] == true;
            }
            if upgrade {
                Some(upgraded(&asked.command, &result, links))
            } else {
                told(&asked, &result, links)
            }
        }
    };
    if let Some(message) = message {
        view_of(session).set_message(Some(message));
    }
}

/// What the status line says of the answer that came with the index:
/// nothing while the answer is still not complete. `links` is the
/// count of the links of the document the answer rebuilt.
fn told(asked: &Asked, result: &Value, links: usize) -> Option<String> {
    if result["complete"] != true {
        return None;
    }
    Some(say(asked, result, links))
}

fn say(asked: &Asked, result: &Value, links: usize) -> String {
    if asked.command == "sym.references" {
        return match links {
            0 => "indexed: no references".to_owned(),
            1 => "indexed: 1 reference".to_owned(),
            n => format!("indexed: {n} references"),
        };
    }
    if result["followed"] == true && asked.found {
        return "indexed: no other definition".to_owned();
    }
    match result["candidates"].as_array().map_or(0, Vec::len) {
        1 => "indexed: 1 definition".to_owned(),
        n => format!("indexed: {n} definitions"),
    }
}

/// What the status line says of the answer a later job brought: its
/// source and what it counts. `links` is the count of the links of the
/// `sym.references` document the answer rebuilt.
fn upgraded(command: &str, result: &Value, links: usize) -> String {
    let source = result["source"].as_str().unwrap_or("none");
    let (count, one, many) = if command == "sym.references" {
        (links, "reference", "references")
    } else {
        let candidates = result["candidates"].as_array().map_or(0, Vec::len);
        (candidates, "definition", "definitions")
    };
    let noun = if count == 1 { one } else { many };
    format!("{source}: {count} {noun}")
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
            jobs: vec![job.into()],
            found: true,
            followed: false,
        }
    }

    fn of(command: &str) -> Asked {
        Asked {
            command: command.into(),
            ..asked("job-1")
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

    fn noted(command: &'static str, found: bool) -> Noted<'static> {
        Noted {
            command,
            name: "helper",
            found,
            followed: false,
            job: None,
        }
    }

    #[test]
    fn an_answer_that_names_a_later_job_is_noted_with_it() {
        let later = Ok(json!({"name": "helper", "complete": false, "followed": true, "job": "j7"}));
        assert_eq!(
            noted_answer("sym.definition", &later),
            Some(Noted {
                followed: true,
                job: Some("j7"),
                ..noted("sym.definition", true)
            })
        );
        let not_yet = Err(
            Error::not_found("sym.not_found", "no definition of `helper` yet")
                .with_data("name", json!("helper"))
                .with_data("complete", json!(false))
                .with_data("job", json!("j8")),
        );
        assert_eq!(
            noted_answer("sym.definition", &not_yet).and_then(|noted| noted.job),
            Some("j8")
        );
    }

    #[test]
    fn only_an_incomplete_definition_or_references_answer_is_noted() {
        let incomplete = Ok(json!({"name": "helper", "complete": false}));
        let complete = Ok(json!({"name": "helper", "complete": true}));
        assert_eq!(
            noted_answer("sym.definition", &incomplete),
            Some(noted("sym.definition", true))
        );
        assert_eq!(
            noted_answer("sym.references helper", &incomplete),
            Some(noted("sym.references", true))
        );
        assert_eq!(noted_answer("sym.definition", &complete), None);
        assert_eq!(noted_answer("sym.references", &complete), None);
        assert_eq!(noted_answer("sym.search", &incomplete), None);
        assert_eq!(noted_answer("doc.outline", &incomplete), None);
        assert_eq!(
            noted_answer("sym.definition", &Ok(json!({"complete": false}))),
            None
        );
        assert_eq!(noted_answer("", &incomplete), None);
    }

    fn not_found(complete: bool) -> Result<Value, Error> {
        Err(
            Error::not_found("sym.not_found", "no definition of `helper`")
                .with_data("name", json!("helper"))
                .with_data("complete", json!(complete)),
        )
    }

    #[test]
    fn a_name_not_found_before_the_index_is_noted_as_found_nowhere() {
        assert_eq!(
            noted_answer("sym.definition", &not_found(false)),
            Some(noted("sym.definition", false))
        );
        assert_eq!(noted_answer("sym.definition", &not_found(true)), None);
        assert_eq!(noted_answer("sym.search", &not_found(false)), None);
        let no_name = Err(Error::not_found("sym.no_identifier", "no name here")
            .with_data("complete", json!(false)));
        assert_eq!(noted_answer("sym.definition", &no_name), None);
    }

    fn job(id: &str, command: &str, state: State) -> (String, String, State) {
        (id.to_owned(), command.to_owned(), state)
    }

    #[test]
    fn the_awaited_job_is_the_last_running_or_done_index_job() {
        let jobs = [
            job("j1", "sym.index", State::Running),
            job("j2", "sym.index", State::Done),
            job("j3", "doc.highlight", State::Running),
            job("j4", "sym.index", State::Cancelled),
            job("j5", "doc.highlight", State::Done),
        ];
        assert_eq!(awaited_job(&jobs), Some("j2".to_owned()));
        let only_other = [job("j3", "doc.highlight", State::Running)];
        assert_eq!(awaited_job(&only_other), None);
        let failed = [job("j4", "sym.index", State::Error)];
        assert_eq!(awaited_job(&failed), None);
        assert_eq!(awaited_job(&[]), None);
    }

    #[test]
    fn a_re_ask_still_incomplete_says_nothing_and_a_complete_one_says_what_it_found() {
        let incomplete = json!({"complete": false, "candidates": [1, 2]});
        assert_eq!(told(&of("sym.definition"), &incomplete, 0), None);
        assert_eq!(told(&of("sym.references"), &incomplete, 3), None);
        assert_eq!(
            told(&of("sym.definition"), &json!({"candidates": [1]}), 0),
            None
        );
        let two = json!({"complete": true, "candidates": [1, 2]});
        assert_eq!(
            told(&of("sym.definition"), &two, 0).as_deref(),
            Some("indexed: 2 definitions")
        );
        let one = json!({"complete": true, "candidates": [1]});
        assert_eq!(
            told(&of("sym.definition"), &one, 0).as_deref(),
            Some("indexed: 1 definition")
        );
        let followed = json!({"complete": true, "followed": true});
        assert_eq!(
            told(&of("sym.definition"), &followed, 0).as_deref(),
            Some("indexed: no other definition")
        );
        let found_nowhere = Asked {
            found: false,
            ..of("sym.definition")
        };
        let followed_one = json!({"complete": true, "followed": true, "candidates": [1]});
        assert_eq!(
            told(&found_nowhere, &followed_one, 0).as_deref(),
            Some("indexed: 1 definition")
        );
        let refs = json!({"complete": true});
        assert_eq!(
            told(&of("sym.references"), &refs, 0).as_deref(),
            Some("indexed: no references")
        );
        assert_eq!(
            told(&of("sym.references"), &refs, 1).as_deref(),
            Some("indexed: 1 reference")
        );
        assert_eq!(
            told(&of("sym.references"), &refs, 4).as_deref(),
            Some("indexed: 4 references")
        );
    }
}
