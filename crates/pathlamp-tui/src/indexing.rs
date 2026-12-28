//! Whether the session is indexing: the status line says `indexing…`
//! while a `sym.index` job runs, so a reader who asked for a
//! definition knows the answer is not whole yet. And what they asked
//! meanwhile, by a key or at the `:` prompt, is asked again when the
//! index is ready ([`keys_ran`]):
//!
//! * a list (of references, callers, callees, or several definitions) is
//!   filled in where it is ([`fill`]), whatever was done in it, unless
//!   the reader or a script has left it; an open prompt delays that;
//! * a definition that was followed, or not found, is asked again
//!   ([`reask`]) unless the reader did anything or the session moved; one
//!   asked in a list is, and the list is filled in too.
//!
//! What a script asks is answered once: its answer says `complete`.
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

use pathlamp_core::command::{Error, Event as Published, parse_command_string};
use pathlamp_core::jobs::State;
use pathlamp_core::runtime::Event;
use pathlamp_core::{Ran, Session};
use serde_json::{Value, json};

use crate::EventLoop;
use crate::view::ViewState;

/// What a key, or the `:` prompt, asked while the answer was not
/// complete, and got no list for, noted to be asked again when a job it
/// waits for is done: the `sym.index` job, and the job of a provider whose
/// answer comes later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    /// One of [`COMMANDS`].
    pub(crate) command: String,
    /// The name the answer was for.
    pub(crate) name: String,
    /// The path the question gave, else that of the document the reader
    /// was in when the key was pressed; in a list, the root of the project
    /// the name was looked up in.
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

/// The list that a key, or the `:` prompt, asked for while the answer was
/// not complete, for as long as the reader has it in front.
#[derive(Debug, Clone, PartialEq, Eq)]
struct List {
    /// The path of the list, and the command that made it.
    path: String,
    command: String,
    /// The jobs that will bring more, each until it ends.
    jobs: Vec<String>,
    /// The kind of job that ended, once one has: the list is to be filled
    /// in, as soon as no prompt is open over it.
    due: Option<Ended>,
}

/// The kind of job a list waited for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// `sym.index`, which was cancelled too: another may have replaced it.
    Index,
    /// A provider's, whose answer the list has then.
    Later,
    /// A provider's, which was cancelled or ended in an error: the list
    /// says that it was not answered, and nobody is asked again.
    Unanswered,
}

/// The `sym.index` jobs known to be running, and the client's
/// subscription to the events that say so.
#[derive(Default)]
pub(crate) struct Indexing {
    jobs: BTreeSet<String>,
    asked: Option<Asked>,
    due: Option<Due>,
    list: Option<List>,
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

    /// The reader did something, with a key, the mouse or a paste: nothing
    /// is asked again but for a list, which waits until the reader leaves
    /// it ([`shows`](Self::shows)).
    pub(crate) fn acted(&mut self) {
        self.asked = None;
    }

    /// The session's current document is `path`: a list that is another
    /// was left, and is not filled in.
    fn shows(&mut self, path: Option<&str>) {
        self.list.take_if(|list| Some(list.path.as_str()) != path);
    }

    /// What is noted was asked again, and put the reader `at` its answer:
    /// the one candidate, `followed`, or a list, which waits as one then.
    fn answered(&mut self, at: (String, usize), followed: bool) {
        let Some(asked) = &mut self.asked else {
            return;
        };
        if followed {
            (asked.followed, asked.at) = (true, at);
        } else {
            self.list = self.asked.take().map(|asked| List {
                path: at.0,
                command: asked.command,
                jobs: asked.jobs,
                due: None,
            });
        }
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
    /// ended with its provider failed asks nothing: the answer stands. A
    /// list looks again also when a job was cancelled, or a provider's
    /// ended in an error.
    fn ended(&mut self, job: &str, event: &Published) {
        self.list_waited(job, event);
        self.asked_waited(job, event);
    }

    fn list_waited(&mut self, job: &str, event: &Published) {
        let list = self.list.as_mut();
        let Some(list) = list.filter(|list| list.jobs.iter().any(|awaited| awaited == job)) else {
            return;
        };
        list.jobs.retain(|awaited| awaited != job);
        let later = event.data["command"] != "sym.index";
        match event.data["state"].as_str() {
            // The session has made the list say so.
            Some("done") if later && event.data["result"].get("failed").is_some() => {}
            Some("done") if later => list.due = Some(Ended::Later),
            Some("done" | "cancelled") if !later => list.due = Some(Ended::Index),
            Some("cancelled") => list.due = Some(Ended::Unanswered),
            Some("error") => {
                if later {
                    list.due = Some(Ended::Unanswered);
                }
                self.due = Some(Due::Failed(failure(event)));
            }
            _ => {}
        }
        self.drop_settled();
    }

    /// Drops the list that waits for nothing any more.
    fn drop_settled(&mut self) {
        self.list
            .take_if(|list| list.jobs.is_empty() && list.due.is_none());
    }

    fn asked_waited(&mut self, job: &str, event: &Published) {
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
                Some(Due::Tell(upgraded(&asked.command, result)))
            }
            Some("done") if later => Some(Due::Upgrade(waited)),
            Some("done") => Some(Due::Reask(waited)),
            Some("error") => Some(Due::Failed(failure(event))),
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

/// Why the job of `event` failed.
fn failure(event: &Published) -> String {
    let message = event.data["error"]["message"].as_str();
    message.unwrap_or("the index could not be built").to_owned()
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
/// what was noted goes, unless it is a list ([`Indexing::acted`]), which
/// stays beside a question that got none; and an
/// answer of one of [`COMMANDS`] that is not complete, `sym.not_found`
/// included, is noted, with the jobs it waits for: the index job, and the
/// later job the answer names. What the `:` prompt ran is noted as if the
/// key was bound to it. `document` is the id of the document the view
/// showed when the key was pressed.
pub(crate) fn keys_ran(session: &mut Session, ran: &[Ran], document: Option<String>) {
    let noted = ran.last().and_then(|(command, result)| {
        let (method, params) = parse_command_string(command).ok()?;
        if method == "prompt.accept" {
            return crate::prompt::take_asked(session);
        }
        noted_answer(&method, &params, result)
    });
    view_of(session).indexing.acted();
    let Some(noted) = noted else {
        return;
    };
    let looked_up = |document: String| {
        let line = view_of(session).active().position()?.line;
        let root = session.project_in_list(&document, line);
        Some(root.map_or(document, |root| root.to_string_lossy().into_owned()))
    };
    let Some(document) = noted.path.or_else(|| document.and_then(looked_up)) else {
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
        .chain(noted.job)
        .collect();
    if jobs.is_empty() {
        return;
    }
    let indexing = &mut view_of(session).indexing;
    if noted.found && !noted.followed {
        indexing.list = Some(List {
            path: at.0,
            command: noted.command,
            jobs,
            due: None,
        });
        return;
    }
    indexing.note(Asked {
        command: noted.command,
        name: noted.name,
        document,
        at,
        jobs,
        found: noted.found,
        followed: noted.followed,
    });
}

/// The commands whose answers are asked again.
const COMMANDS: [&str; 4] = [
    "sym.definition",
    "sym.references",
    "sym.callers",
    "sym.callees",
];

/// What [`noted_answer`] takes from an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Noted {
    /// The command's name.
    command: String,
    name: String,
    /// The path the question gave.
    path: Option<String>,
    /// Whether anything was found.
    found: bool,
    /// Whether the one candidate was jumped to.
    followed: bool,
    /// The later job the answer names.
    job: Option<String>,
}

/// What to note of an answer worth noting: one of [`COMMANDS`], asked
/// with `params`, that is not complete, a result or a `sym.not_found`
/// error.
pub(crate) fn noted_answer(
    command: &str,
    params: &Value,
    result: &Result<Value, Error>,
) -> Option<Noted> {
    if !COMMANDS.contains(&command) {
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
    let text = |value: &Value| value.as_str().map(str::to_owned);
    Some(Noted {
        command: command.to_owned(),
        name: text(name)?,
        path: text(&params["path"]),
        found,
        followed,
        job: job.and_then(text),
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
/// complete, when a job it waits for has ended.
/// Called first in a dispatch, so that the frame shows the answer. A
/// failed job shows its message; a session moved elsewhere meanwhile
/// asks nothing. A wait for another job goes on from where the answer
/// asked again put the reader. A list is not asked for here, but filled in
/// once the view has followed the session ([`fill`]).
pub(crate) fn reask(session: &mut Session) {
    refresh(session);
    let shown = current_path(session);
    view_of(session).indexing.shows(shown.as_deref());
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
            if let Some(at) = place(session) {
                view_of(session)
                    .indexing
                    .answered(at, result["followed"] == true);
            }
            if upgrade {
                Some(upgraded(&asked.command, &result))
            } else {
                told(&asked, &result)
            }
        }
    };
    if let Some(message) = message {
        view_of(session).set_message(Some(message));
    }
}

/// Fills in the list the reader has in front, when a job its answer waited
/// for has ended: the session makes it again in place
/// (`Session::fill_list`), and the view shows it as it shows a reloaded
/// document. It waits for the jobs that the session says will bring more
/// then. Not under an open prompt, which was opened over the list as it
/// was: once that has closed, if the list is still there. Called when the
/// view has followed the session, whose place in the list is the view's. A
/// list that [`reask`] has just left is filled in behind.
pub(crate) fn fill(session: &mut Session) {
    let due = |list: &List| list.due.map(|due| (list.clone(), due));
    let Some((mut list, due)) = view_of(session).indexing.list.as_ref().and_then(due) else {
        return;
    };
    if crate::prompt::is_open(session) {
        return;
    }
    let is_shown = current_path(session).as_ref() == Some(&list.path);
    if is_shown {
        crate::front_end::report_view(session);
    }
    let message = match session.fill_list(&list.path) {
        None => {
            list.jobs.clear();
            None
        }
        Some(Err(error)) => Some(error.message().to_owned()),
        Some(Ok(filled)) => {
            list.jobs = filled.awaits;
            match due {
                Ended::Later => Some(from_source(&filled.source, &list.command, filled.entries)),
                Ended::Index if filled.complete => Some(indexed(&list.command, filled.entries)),
                Ended::Index | Ended::Unanswered => None,
            }
        }
    };
    list.due = None;
    let indexing = &mut view_of(session).indexing;
    indexing.list = Some(list);
    indexing.drop_settled();
    if !is_shown {
        return;
    }
    crate::view::follow(session);
    if let Some(message) = message {
        view_of(session).set_message(Some(message));
    }
}

fn current_path(session: &Session) -> Option<String> {
    session
        .current_plain()
        .map(|document| document.path.clone())
}

/// What the status line says of the definition that came with the index:
/// nothing while the answer is still not complete.
fn told(asked: &Asked, result: &Value) -> Option<String> {
    if result["complete"] != true {
        return None;
    }
    if result["followed"] == true && asked.found {
        return Some("indexed: no other definition".to_owned());
    }
    Some(indexed(&asked.command, candidates(result)))
}

/// What the status line says of the answer of `command`, with `count`
/// entries, that came with the index.
fn indexed(command: &str, count: usize) -> String {
    match count {
        0 => format!("indexed: no {}", noun(command, 0)),
        count => format!("indexed: {count} {}", noun(command, count)),
    }
}

/// What the status line says of the answer a later job brought.
fn upgraded(command: &str, result: &Value) -> String {
    let source = result["source"].as_str().unwrap_or("none");
    from_source(source, command, candidates(result))
}

/// What the status line says of an answer that a later job brought, or
/// made more of: its sources and what it counts.
fn from_source(source: &str, command: &str, count: usize) -> String {
    format!("{source}: {count} {}", noun(command, count))
}

/// How many candidates a `sym.definition` result has.
fn candidates(result: &Value) -> usize {
    result["candidates"].as_array().map_or(0, Vec::len)
}

/// What `command` finds, for `count` of them.
fn noun(command: &str, count: usize) -> &'static str {
    let (one, many) = match command {
        "sym.references" => ("reference", "references"),
        "sym.callers" => ("caller", "callers"),
        "sym.callees" => ("callee", "callees"),
        _ => ("definition", "definitions"),
    };
    if count == 1 { one } else { many }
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

    fn finished(job: &str, state: &str) -> Published {
        Published {
            name: "sym.finished".into(),
            seq: 1,
            data: json!({"job": job, "command": "sym.index", "state": state}),
        }
    }

    /// The end of a provider's job.
    fn later_finished(job: &str, state: &str) -> Published {
        let mut event = finished(job, state);
        event.data["command"] = json!("sym.callers");
        event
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
        indexing.acted();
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

    fn noted(command: &str, found: bool) -> Noted {
        Noted {
            command: command.into(),
            name: "helper".into(),
            path: None,
            found,
            followed: false,
            job: None,
        }
    }

    /// [`noted_answer`] of a question with no parameters.
    fn noted_answer(command: &str, result: &Result<Value, Error>) -> Option<Noted> {
        super::noted_answer(command, &json!({}), result)
    }

    #[test]
    fn an_answer_that_names_a_later_job_is_noted_with_it() {
        let later = Ok(json!({"name": "helper", "complete": false, "followed": true, "job": "j7"}));
        assert_eq!(
            noted_answer("sym.definition", &later),
            Some(Noted {
                followed: true,
                job: Some("j7".into()),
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
            Some("j8".into())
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
            noted_answer("sym.references", &incomplete),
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
        let definition = asked("job-1");
        let incomplete = json!({"complete": false, "candidates": [1, 2]});
        assert_eq!(told(&definition, &incomplete), None);
        assert_eq!(told(&definition, &json!({"candidates": [1]})), None);
        let two = json!({"complete": true, "candidates": [1, 2]});
        assert_eq!(
            told(&definition, &two).as_deref(),
            Some("indexed: 2 definitions")
        );
        let followed = json!({"complete": true, "followed": true});
        assert_eq!(
            told(&definition, &followed).as_deref(),
            Some("indexed: no other definition")
        );
        let found_nowhere = Asked {
            found: false,
            ..definition
        };
        let followed_one = json!({"complete": true, "followed": true, "candidates": [1]});
        assert_eq!(
            told(&found_nowhere, &followed_one).as_deref(),
            Some("indexed: 1 definition")
        );
    }

    #[test]
    fn a_filled_list_is_told_by_what_it_lists_and_how_many() {
        assert_eq!(indexed("sym.references", 0), "indexed: no references");
        assert_eq!(indexed("sym.references", 1), "indexed: 1 reference");
        assert_eq!(indexed("sym.references", 4), "indexed: 4 references");
        assert_eq!(indexed("sym.callers", 0), "indexed: no callers");
        assert_eq!(indexed("sym.callers", 1), "indexed: 1 caller");
        assert_eq!(indexed("sym.callees", 2), "indexed: 2 callees");
        assert_eq!(from_source("double", "sym.callees", 1), "double: 1 callee");
    }

    fn waiting(jobs: &[&str]) -> Indexing {
        Indexing {
            list: Some(List {
                path: "results:x".into(),
                command: "sym.callers".into(),
                jobs: jobs.iter().map(|job| (*job).to_owned()).collect(),
                due: None,
            }),
            ..Indexing::default()
        }
    }

    #[test]
    fn a_list_waits_until_it_is_left_whatever_the_reader_does_in_it() {
        let mut indexing = waiting(&["job-1"]);
        indexing.note(asked("job-1"));
        indexing.acted();
        assert!(!indexing.is_noted());
        indexing.shows(Some("results:x"));
        assert!(indexing.list.is_some());
        indexing.take(&finished("job-1", "done"));
        assert_eq!(indexing.due(), None);
        assert_eq!(indexing.list.as_ref().unwrap().due, Some(Ended::Index));
        indexing.shows(Some("/p/main.rs"));
        assert!(indexing.list.is_none(), "left before it was filled in");
    }

    #[test]
    fn a_list_looks_again_when_its_index_job_or_a_later_one_was_cancelled() {
        let mut indexing = waiting(&["job-1", "job-2"]);
        let later = later_finished("job-2", "cancelled");
        indexing.take(&later);
        let list = indexing.list.as_ref().unwrap();
        assert_eq!((list.jobs.len(), list.due), (1, Some(Ended::Unanswered)));
        indexing.take(&finished("job-1", "cancelled"));
        assert_eq!(indexing.list.as_ref().unwrap().due, Some(Ended::Index));

        let mut indexing = waiting(&["job-2"]);
        indexing.take(&later);
        let list = indexing.list.as_ref().unwrap();
        assert_eq!((list.jobs.len(), list.due), (0, Some(Ended::Unanswered)));
        indexing.shows(Some("/p/main.rs"));
        assert!(indexing.list.is_none(), "left before it was filled in");
    }

    /// The session has filled it in already when the job of a provider that
    /// failed ends.
    #[test]
    fn a_list_whose_later_job_ended_in_an_error_looks_again_but_not_when_its_provider_failed() {
        let mut indexing = waiting(&["job-2"]);
        let mut event = later_finished("job-2", "error");
        event.data["error"] = json!({"code": 1000, "message": "it broke"});
        indexing.take(&event);
        let list = indexing.list.as_ref().unwrap();
        assert_eq!(list.due, Some(Ended::Unanswered));
        assert_eq!(indexing.due(), Some(Due::Failed("it broke".into())));

        let mut indexing = waiting(&["job-2"]);
        let mut event = later_finished("job-2", "done");
        event.data["result"] = json!({"failed": "double: exited with 2"});
        indexing.take(&event);
        assert!(indexing.list.is_none());
        assert_eq!(indexing.due(), None);
    }

    #[test]
    fn a_list_whose_index_failed_waits_no_more_and_its_message_is_told() {
        let mut indexing = waiting(&["job-1"]);
        let mut event = finished("job-1", "error");
        event.data["error"] = json!({"code": 1000, "message": "the index broke"});
        indexing.take(&event);
        assert!(indexing.list.is_none());
        assert_eq!(indexing.due(), Some(Due::Failed("the index broke".into())));
    }
}
