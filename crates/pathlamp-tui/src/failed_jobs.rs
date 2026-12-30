//! A job that the reader started in the viewer, by a key, a mouse gesture
//! or at the `:` prompt, and that ends with an error says so in the status
//! line's message slot: the message of its error, as that of a command that
//! fails at once ([`crate::front_end`]).
//!
//! The client keeps the id of each such job from the answer of the command
//! ([`keys_ran`]), and that of the job that reads the file shown
//! ([`crate::reading`]), until the job has ended, and hears of the end by the
//! session's `job.finished` events, for which it is subscribed only while it
//! keeps an id. So nothing is said of a job that nobody asked for (the
//! change marks, the indexing), nor of one that another client started. A
//! cancelled job says nothing either; that is told by its state, for an
//! error can have the code of a cancellation (`git.timeout`).
//!
//! User commands and hooks, project searches and what looks for symbols tell
//! of their failures themselves ([`crate::user_output`], [`crate::results`],
//! [`crate::indexing`]): [`tells_itself`].

use std::collections::BTreeSet;
use std::sync::mpsc::Receiver;

use pathlamp_core::command::Event as Published;
use pathlamp_core::jobs::State;
use pathlamp_core::{Ran, Session};
use serde_json::{Value, json};

use crate::view::ViewState;

/// The jobs of the reader's that run.
#[derive(Default)]
pub(crate) struct FailedJobs {
    asked: BTreeSet<String>,
    /// The session's `job.finished` events, while a job is asked for.
    finished: Option<Receiver<Published>>,
}

/// The job that `method`, which answered `result`, has started: its handle,
/// or the job named in a larger answer. A command that asks about a job
/// (`job.*`) has started none.
pub(crate) fn started(method: &str, result: &Value) -> Option<String> {
    let runs = result
        .get("state")
        .is_none_or(|state| state.as_str() == Some("running"));
    if !runs || method.starts_with("job.") {
        return None;
    }
    result.get("job")?.as_str().map(str::to_owned)
}

/// Keeps the jobs that the commands of a key or a gesture have started, that
/// of a line of the `:` prompt too, which `prompt.accept` does not answer.
pub(crate) fn keys_ran(session: &mut Session, ran: &[Ran]) {
    for (command, result) in ran {
        let Ok(result) = result else { continue };
        let method = command.split_whitespace().next().unwrap_or_default();
        let job = match method {
            "prompt.accept" => crate::prompt::take_started(session),
            _ => started(method, result),
        };
        if let Some(job) = job {
            keep(session, job);
        }
    }
}

/// Keeps `job` while it runs. Its end has been published already when it
/// ended between the command and this, as in the course of a gesture: then
/// it is told now, and there is nothing to keep.
pub(crate) fn keep(session: &mut Session, job: String) {
    let runs = |(id, _, state): &(String, String, State)| *id == job && *state == State::Running;
    if !session.jobs_as_known().iter().any(runs) {
        let status = session.dispatch("job.status", json!({ "job": job }));
        if let Some(told) = status.ok().as_ref().and_then(failure) {
            view_of(session).set_message(Some(told));
        }
        return;
    }
    if view_of(session).failed_jobs.finished.is_none() {
        let bus = session.registry().bus();
        let finished = bus.subscribe_in_process("job.finished");
        view_of(session).failed_jobs.finished = Some(finished);
    }
    view_of(session).failed_jobs.asked.insert(job);
}

/// Sets the status line's message when a job that is kept has failed since
/// the last dispatch, and forgets those that have ended.
pub(crate) fn refresh(session: &mut Session) {
    let jobs = &mut view_of(session).failed_jobs;
    let ended: Vec<Published> = jobs.finished.iter().flat_map(Receiver::try_iter).collect();
    let told = ended
        .iter()
        .filter(|event| {
            let job = event.data["job"].as_str();
            job.is_some_and(|job| jobs.asked.remove(job))
        })
        .filter_map(|event| failure(&event.data))
        .next_back();
    if jobs.asked.is_empty() {
        jobs.finished = None;
    }
    if told.is_some() {
        view_of(session).set_message(told);
    }
}

/// What is said of a job that has ended with `status`.
fn failure(status: &Value) -> Option<String> {
    if status["state"] != "error" || tells_itself(status["command"].as_str()?) {
        return None;
    }
    status["error"]["message"].as_str().map(str::to_owned)
}

/// Whether the failure of a job of `command` is told elsewhere, in words of
/// its own.
fn tells_itself(command: &str) -> bool {
    command == "search.tree"
        || ["user.", "hook:", "sym."]
            .iter()
            .any(|start| command.starts_with(start))
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use pathlamp_core::command::{
        CommandSpec, Error, Layer, NoParams, RegisterError, Registry, Stability,
    };
    use pathlamp_core::jobs;

    use super::*;

    /// `test.fails`: a job that fails at once.
    fn fails(registry: &mut Registry) -> Result<(), RegisterError> {
        let spec = CommandSpec::new(
            "test.fails",
            Layer::Primitive,
            Stability::Internal,
            "Fails.",
        );
        jobs::register(registry, spec, |_: NoParams| {
            Ok::<_, Error>(|_: &jobs::Worker| {
                Err::<Value, _>(Error::internal("test.failed", "broken\nin two"))
            })
        })
    }

    fn session() -> Session {
        Session::with_extensions(&[crate::register, fails])
    }

    /// Runs `command` as a key does.
    fn ran(session: &mut Session, command: &str) -> Ran {
        let answer = session.dispatch(command, json!({}));
        (command.to_owned(), answer)
    }

    /// Waits until no job runs, and collects them.
    fn collect(session: &mut Session) {
        let give_up = Instant::now() + Duration::from_secs(20);
        let runs = |(_, _, state): &(String, String, State)| *state == State::Running;
        while session.jobs_as_known().iter().any(runs) {
            assert!(Instant::now() < give_up, "a job still runs");
            std::thread::sleep(Duration::from_millis(1));
            session.collect_jobs();
        }
    }

    fn message(session: &mut Session) -> Option<String> {
        view_of(session).message_shown()
    }

    /// Nothing is kept, and no event is queued for nobody.
    fn assert_keeps_nothing(session: &mut Session) {
        let jobs = &view_of(session).failed_jobs;
        assert!(jobs.asked.is_empty(), "{:?}", jobs.asked);
        assert!(jobs.finished.is_none());
    }

    #[test]
    fn a_job_that_has_ended_before_it_is_kept_says_why_and_is_not_kept() {
        let mut session = session();
        let ran = ran(&mut session, "test.fails");
        collect(&mut session);
        refresh(&mut session);
        keys_ran(&mut session, &[ran]);
        // One row: the line break is no more.
        assert_eq!(
            message(&mut session).as_deref(),
            Some("broken\u{fffd}in two")
        );
        assert_keeps_nothing(&mut session);
    }

    #[test]
    fn a_job_is_forgotten_when_it_has_ended() {
        let mut session = session();
        let ran = ran(&mut session, "test.fails");
        keys_ran(&mut session, &[ran]);
        assert_eq!(view_of(&mut session).failed_jobs.asked.len(), 1);
        collect(&mut session);
        refresh(&mut session);
        assert!(message(&mut session).is_some());
        assert_keeps_nothing(&mut session);
    }

    /// Another client's, for instance.
    #[test]
    fn a_job_that_the_reader_only_asks_about_is_not_kept() {
        let handle = json!({"job": "j1", "state": "running"});
        assert_eq!(started("git.show", &handle).as_deref(), Some("j1"));
        assert_eq!(started("job.status", &handle), None);
        // As `view.format` names the job it waits for.
        let waits = json!({"kind": "json", "job": "j2"});
        assert_eq!(started("view.format", &waits).as_deref(), Some("j2"));
    }

    #[test]
    fn what_a_job_that_tells_itself_came_to_is_left_to_it() {
        let failed = |command: &str| {
            let error = json!({"code": 1000, "message": "broken"});
            failure(&json!({"command": command, "state": "error", "error": error}))
        };
        for command in ["user.x", "hook:doc.opened", "search.tree", "sym.index"] {
            assert_eq!(failed(command), None, "{command}");
        }
        for command in ["git.show", "git.marks", "search.files", "doc.format"] {
            assert_eq!(failed(command).as_deref(), Some("broken"), "{command}");
        }
    }
}
