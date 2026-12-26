//! The job table: every known job, its state and outcome, and which
//! finished jobs are still kept. Pure: no threads, no I/O; the
//! [`Jobs`](super::Jobs) slot drives it from the main thread.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pathlamp_command::Error;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

/// How many newer finished jobs a finished job outlives: it is dropped
/// when the next one after these finishes (`docs/decisions.md`, P19).
pub const KEPT_NEWER: usize = 100;

/// Where a job is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Started and not finished.
    Running,
    /// Finished with a result.
    Done,
    /// Finished with an error.
    Error,
    /// Cancelled with `job.cancel` before it finished.
    Cancelled,
}

/// A job's status, as `job.status` and `job.finished` give it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Status {
    /// The job's id.
    pub job: String,
    /// The command that started it.
    pub command: String,
    /// `running`, `done`, `error` or `cancelled`.
    pub state: State,
    /// The job's result, once it is `done`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// The job's error, once it is `error`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Value>")]
    pub error: Option<Error>,
}

struct Entry {
    command: String,
    state: State,
    /// The result or error, once the job is `done` or `error`.
    outcome: Option<Result<Value, Error>>,
    cancel: Arc<AtomicBool>,
    /// Whether the client started it for what it shows, and nobody was
    /// told its id.
    own: bool,
}

/// Every known job: running ones, and finished ones until
/// [`KEPT_NEWER`] newer jobs have finished after them. The client's own
/// ([`Table::start_own`]) are counted by themselves, so that however many
/// they are, they cost no result that somebody waits for.
#[derive(Default)]
pub struct Table {
    /// The number of the last job started; ids are `j1`, `j2`, …
    last: u64,
    entries: BTreeMap<u64, Entry>,
    /// The finished jobs still kept, oldest first.
    finished: VecDeque<u64>,
    /// The client's own among them, which are not in `finished`.
    finished_own: VecDeque<u64>,
}

/// A job's id as clients see it.
pub fn id(number: u64) -> String {
    format!("j{number}")
}

/// The number of the job `id` names, if it names one.
pub fn number(id: &str) -> Option<u64> {
    id.strip_prefix('j')?
        .parse()
        .ok()
        .filter(|n| *n > 0 && !id[1..].starts_with('0'))
}

impl Table {
    /// Starts a job of `command`: its number, and the flag that
    /// cancellation sets.
    pub fn start(&mut self, command: &str) -> (u64, Arc<AtomicBool>) {
        self.enter(command, false)
    }

    /// [`start`](Table::start) for a job the client needs for what it
    /// shows.
    pub fn start_own(&mut self, command: &str) -> (u64, Arc<AtomicBool>) {
        self.enter(command, true)
    }

    /// Somebody is told the id of the running job `number`: it is no
    /// longer the client's own.
    pub fn hand_out(&mut self, number: u64) {
        if let Some(entry) = self.entries.get_mut(&number)
            && entry.state == State::Running
        {
            entry.own = false;
        }
    }

    fn enter(&mut self, command: &str, own: bool) -> (u64, Arc<AtomicBool>) {
        self.last += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.entries.insert(
            self.last,
            Entry {
                command: command.to_owned(),
                state: State::Running,
                outcome: None,
                cancel: Arc::clone(&cancel),
                own,
            },
        );
        (self.last, cancel)
    }

    /// The worker of job `number` ended with `outcome`. Returns the
    /// job's status if this finished it; `None` when it was no longer
    /// running (cancelled first) or is unknown.
    pub fn finish(&mut self, number: u64, outcome: Result<Value, Error>) -> Option<Status> {
        let entry = self.entries.get_mut(&number)?;
        if entry.state != State::Running {
            return None;
        }
        entry.state = if outcome.is_ok() {
            State::Done
        } else {
            State::Error
        };
        entry.outcome = Some(outcome);
        self.finished(number)
    }

    /// Cancels job `number`: sets its flag and marks it `cancelled` at
    /// once. `Ok(Some(status))` if this finished it, `Ok(None)` if it
    /// had already finished, `Err` if it is unknown.
    pub fn cancel(&mut self, number: u64) -> Result<Option<Status>, ()> {
        let entry = self.entries.get_mut(&number).ok_or(())?;
        if entry.state != State::Running {
            return Ok(None);
        }
        entry.cancel.store(true, Ordering::SeqCst);
        entry.state = State::Cancelled;
        Ok(self.finished(number))
    }

    /// Records that `number` finished, drops the finished job that now
    /// has more than [`KEPT_NEWER`] newer finished jobs of its sort, and
    /// returns the status of `number`.
    fn finished(&mut self, number: u64) -> Option<Status> {
        let status = self.status(number);
        let own = self.entries.get(&number).is_some_and(|entry| entry.own);
        let finished = if own {
            &mut self.finished_own
        } else {
            &mut self.finished
        };
        finished.push_back(number);
        while finished.len() > KEPT_NEWER + 1 {
            if let Some(dropped) = finished.pop_front() {
                self.entries.remove(&dropped);
            }
        }
        status
    }

    /// The state of job `number`, if known.
    pub fn state(&self, number: u64) -> Option<State> {
        self.entries.get(&number).map(|entry| entry.state)
    }

    /// The status of job `number`, if known: `job`, `command`, `state`,
    /// and `result` or `error` once there is one.
    pub fn status(&self, number: u64) -> Option<Status> {
        let entry = self.entries.get(&number)?;
        let (result, error) = match &entry.outcome {
            Some(Ok(result)) => (Some(result.clone()), None),
            Some(Err(error)) => (None, Some(error.clone())),
            None => (None, None),
        };
        Some(Status {
            job: id(number),
            command: entry.command.clone(),
            state: entry.state,
            result,
            error,
        })
    }

    /// Every known job, oldest first: number, command and state.
    pub fn list(&self) -> impl Iterator<Item = (u64, &str, State)> {
        self.entries
            .iter()
            .map(|(number, entry)| (*number, entry.command.as_str(), entry.state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn ids_are_j_and_a_number_from_one() {
        let mut table = Table::default();
        assert_eq!(id(table.start("test.slow").0), "j1");
        assert_eq!(id(table.start("test.slow").0), "j2");
        assert_eq!(number("j12"), Some(12));
        for bad in ["", "j", "12", "j0", "j012", "jx", "k1", "j-1"] {
            assert_eq!(number(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_job_runs_until_its_worker_finishes() {
        let mut table = Table::default();
        let (n, _) = table.start("test.slow");
        assert_eq!(table.state(n), Some(State::Running));
        assert_eq!(table.status(n).unwrap().state, State::Running);
        let status = table.finish(n, Ok(json!({"x": 1}))).unwrap();
        assert_eq!(
            serde_json::to_value(&status).unwrap(),
            json!({"job": "j1", "command": "test.slow", "state": "done", "result": {"x": 1}})
        );
        assert_eq!(table.status(n), Some(status));
    }

    #[test]
    fn an_error_outcome_is_state_error_with_the_error() {
        let mut table = Table::default();
        let (n, _) = table.start("test.slow");
        let status = table
            .finish(n, Err(Error::not_found("test.gone", "gone")))
            .unwrap();
        assert_eq!(status.state, State::Error);
        let error = status.error.unwrap();
        assert_eq!(error.code(), 1001);
        assert_eq!(error.kind(), "test.gone");
    }

    #[test]
    fn cancel_sets_the_flag_and_finishes_at_once() {
        let mut table = Table::default();
        let (n, flag) = table.start("test.slow");
        let status = table.cancel(n).unwrap().unwrap();
        assert!(flag.load(Ordering::SeqCst));
        assert_eq!(status.state, State::Cancelled);
        // The worker's late outcome changes nothing.
        assert_eq!(table.finish(n, Ok(json!(1))), None);
        assert_eq!(table.state(n), Some(State::Cancelled));
        // Cancelling again, or a finished job, does nothing.
        assert_eq!(table.cancel(n), Ok(None));
        assert_eq!(table.cancel(99), Err(()));
    }

    #[test]
    fn the_hundred_and_first_newer_finished_job_drops_a_finished_one() {
        let mut table = Table::default();
        let (first, _) = table.start("test.slow");
        table.finish(first, Ok(json!(null)));
        for _ in 0..KEPT_NEWER {
            let (n, _) = table.start("test.slow");
            table.finish(n, Ok(json!(null)));
        }
        assert_eq!(table.state(first), Some(State::Done));
        let (n, _) = table.start("test.slow");
        table.finish(n, Ok(json!(null)));
        assert_eq!(table.state(first), None);
    }

    /// The client's own, also those that a command has told the id of.
    #[test]
    fn the_clients_own_jobs_drop_only_each_other() {
        let mut table = Table::default();
        let (asked, _) = table.start("test.slow");
        table.finish(asked, Ok(json!(null)));
        let (own, _) = table.start_own("test.slow");
        table.finish(own, Ok(json!(null)));
        let (told, _) = table.start_own("test.slow");
        table.hand_out(told);
        table.finish(told, Ok(json!(null)));
        for _ in 0..=KEPT_NEWER {
            let (n, _) = table.start_own("test.slow");
            table.finish(n, Ok(json!(null)));
        }
        let known = [asked, own, told].map(|n| table.state(n));
        assert_eq!(known, [Some(State::Done), None, Some(State::Done)]);
    }

    #[derive(Debug, Clone)]
    enum Op {
        Start,
        Finish(usize),
        Cancel(usize),
    }

    fn op() -> impl Strategy<Value = Op> {
        prop_oneof![
            Just(Op::Start),
            (0usize..400).prop_map(Op::Finish),
            (0usize..400).prop_map(Op::Cancel),
        ]
    }

    proptest! {
        /// A running job is never dropped; a finished job is kept
        /// exactly while at most `KEPT_NEWER` jobs finished after it.
        #[test]
        fn retention_keeps_running_jobs_and_the_newest_finished(
            ops in proptest::collection::vec(op(), 0..600)
        ) {
            let mut table = Table::default();
            let mut started = Vec::new();
            // Finishing order of every job ever finished.
            let mut finish_order: Vec<u64> = Vec::new();
            for op in ops {
                match op {
                    Op::Start => started.push(table.start("test.x").0),
                    Op::Finish(i) | Op::Cancel(i) if started.is_empty() => { let _ = i; }
                    Op::Finish(i) => {
                        let n = started[i % started.len()];
                        let running = table.state(n) == Some(State::Running);
                        prop_assert_eq!(table.finish(n, Ok(json!(null))).is_some(), running);
                        if running { finish_order.push(n); }
                    }
                    Op::Cancel(i) => {
                        let n = started[i % started.len()];
                        let running = table.state(n) == Some(State::Running);
                        let cancelled = table.cancel(n);
                        prop_assert_eq!(matches!(cancelled, Ok(Some(_))), running);
                        if running { finish_order.push(n); }
                    }
                }
            }
            for &n in &started {
                let state = table.state(n);
                match finish_order.iter().position(|&f| f == n) {
                    None => prop_assert_eq!(state, Some(State::Running)),
                    Some(at) => {
                        let newer = finish_order.len() - at - 1;
                        prop_assert_eq!(state.is_some(), newer <= KEPT_NEWER, "job {} newer {}", n, newer);
                    }
                }
            }
            prop_assert_eq!(
                table.list().count(),
                started.len() - finish_order.len() + finish_order.len().min(KEPT_NEWER + 1)
            );
        }
    }
}
