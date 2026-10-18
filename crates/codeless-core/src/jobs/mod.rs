//! Jobs: commands whose work takes longer than a frame
//! (`docs/command-api.md`, Jobs; `docs/decisions.md`, P19).
//!
//! A job command is registered with [`register`]. Its handler runs on
//! the main thread like any other: it checks its parameters and returns
//! the work to do, which runs on a worker thread of its own while the
//! command returns `{"job":"j12","state":"running"}` at once.
//!
//! **How completion reaches the loop.** The worker never touches the
//! session. It sends its outcome down a channel the [`Jobs`] slot owns,
//! then calls the slot's waker, which the main loop sets to post an
//! event into its own channel (`docs/architecture.md`, Process model).
//! The loop then [collects](Jobs::collect) the outcomes on the main
//! thread: the table is updated, and `job.finished` and
//! `<namespace>.finished` are published on the bus with the job's
//! status, in that order, so a client that sees the event and asks
//! `job.status` sees the job finished. `job.*` handlers collect too,
//! so a session without a loop (`codeless run`) sees completions when
//! it asks.
//!
//! **What a finished job changes in the session.** A job whose result
//! belongs in a state slot (a document's symbols) leaves a hook with
//! [`Jobs::when_done`]. It runs on the main thread, wherever the job's
//! outcome is collected, before the job's `finished` events, and only
//! for a job that ends `done`: a cancelled or failed job's hook is
//! dropped unrun.
//!
//! Cancellation is cooperative: `job.cancel` sets a flag the worker
//! reads with [`Worker::is_cancelled`] and marks the job `cancelled` at
//! once; whatever the worker returns afterwards is dropped.

mod table;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use codeless_command::{Bus, CommandSpec, Error, RegisterError, Registry};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub use table::Status;
pub use table::{KEPT_NEWER, State};
pub(crate) use table::{Table, id, number};

/// What a job command returns at once.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Handle {
    /// The job's id, for `job.status`, `job.wait` and `job.cancel`.
    pub job: String,
    /// Always `running`.
    pub state: State,
}

/// The id of the job a command's result is the handle of, or `None`
/// when the result is not a job handle.
pub fn handle_job(result: &Value) -> Option<&str> {
    result.get("state")?.as_str()?;
    result.get("job")?.as_str()
}

/// What a worker is given: the cancellation flag, and the bus to report
/// progress on.
pub struct Worker {
    job: String,
    namespace: String,
    cancel: Arc<AtomicBool>,
    bus: Bus,
}

impl Worker {
    /// The job's id.
    pub fn job(&self) -> &str {
        &self.job
    }

    /// Whether `job.cancel` was called: the worker should stop soon.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// Publishes `<namespace>.progressed` with the job's id and
    /// `progress`.
    pub fn progress(&self, progress: Value) {
        self.bus.publish(
            &format!("{}.progressed", self.namespace),
            json!({"job": self.job, "progress": progress}),
        );
    }
}

/// The work a job command hands to its worker.
pub(crate) type Work = Box<dyn FnOnce(&Worker) -> Result<Value, Error> + Send>;

/// Called by a worker after it sends its outcome.
type Waker = Box<dyn Fn() + Send>;

/// What [`Jobs::when_done`] is given.
pub(crate) type Done = Box<dyn FnOnce() + Send>;

/// What [`Jobs::on_progress`] is given: called with each `progress`.
pub(crate) type Progressed = Box<dyn FnMut(&Value) + Send>;

/// A worker's outcome.
struct Completion {
    number: u64,
    outcome: Result<Value, Error>,
}

/// The session's jobs: the table, and the channel workers report on.
pub(crate) struct Jobs {
    table: Table,
    /// What to run when a job is collected `done`, by job number.
    done: HashMap<u64, Done>,
    completions: Receiver<Completion>,
    sender: Sender<Completion>,
    waker: Arc<Mutex<Option<Waker>>>,
    bus: Bus,
}

impl Jobs {
    pub(crate) fn new(bus: Bus) -> Self {
        let (sender, completions) = mpsc::channel();
        Jobs {
            table: Table::default(),
            done: HashMap::new(),
            completions,
            sender,
            waker: Arc::default(),
            bus,
        }
    }

    pub(crate) fn table(&self) -> &Table {
        &self.table
    }

    /// Sets what a worker calls once it has reported: the main loop
    /// posts itself an event, and then [`collect`](Jobs::collect)s.
    pub(crate) fn set_waker(&mut self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    }

    /// Whether a main loop serves this session: one has set the waker.
    /// A session without (`codeless run`) answers one caller, who may
    /// wait; a command in a session with a loop may not hold it up.
    pub(crate) fn has_loop(&self) -> bool {
        self.waker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    /// Starts `work` for a job of `command` on a worker thread.
    pub(crate) fn spawn(&mut self, command: &str, work: Work) -> Handle {
        let (number, cancel) = self.table.start(command);
        let worker = Worker {
            job: id(number),
            namespace: command.split('.').next().unwrap_or(command).to_owned(),
            cancel,
            bus: self.bus.clone(),
        };
        let sender = self.sender.clone();
        let waker = Arc::clone(&self.waker);
        thread::spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(|| work(&worker))).unwrap_or_else(|_| {
                Err(Error::internal("job.panicked", "the job's worker panicked"))
            });
            if sender.send(Completion { number, outcome }).is_ok()
                && let Some(wake) = &*waker.lock().unwrap_or_else(|e| e.into_inner())
            {
                wake();
            }
        });
        Handle {
            job: id(number),
            state: State::Running,
        }
    }

    /// Starts `work` as [`spawn`](Jobs::spawn) does, but its progress is
    /// collected like its completion. Stub.
    pub(crate) fn spawn_collecting(&mut self, command: &str, work: Work) -> Handle {
        self.spawn(command, work)
    }

    /// Leaves `hook` to run on the main thread with each progress of
    /// the running job `number`. Stub.
    pub(crate) fn on_progress(&mut self, _number: u64, _hook: Progressed) {}

    /// Leaves `hook` to run on the main thread when the outcome of the
    /// running job `number` is collected and the job is `done`.
    pub(crate) fn when_done(&mut self, number: u64, hook: Done) {
        self.done.insert(number, hook);
    }

    /// Cancels the running job `number`, publishing that it finished;
    /// a finished or unknown job is left as it is.
    pub(crate) fn cancel(&mut self, number: u64) {
        if let Ok(Some(status)) = self.table.cancel(number) {
            self.publish_finished(&status);
        }
    }

    /// Applies every outcome workers have reported.
    pub(crate) fn collect(&mut self) {
        while let Ok(completion) = self.completions.try_recv() {
            self.apply(completion);
        }
    }

    fn apply(&mut self, completion: Completion) {
        let hook = self.done.remove(&completion.number);
        if let Some(status) = self.table.finish(completion.number, completion.outcome) {
            if let (State::Done, Some(hook)) = (status.state, hook) {
                hook();
            }
            self.publish_finished(&status);
        }
    }

    /// Publishes `job.finished` and `<namespace>.finished`.
    pub(crate) fn publish_finished(&self, status: &Status) {
        let namespace = status.command.split('.').next().unwrap_or_default();
        let data = serde_json::to_value(status).expect("a status serialises");
        self.bus.publish("job.finished", data.clone());
        self.bus.publish(&format!("{namespace}.finished"), data);
    }

    /// Waits on this thread for job `job` to finish, applying outcomes
    /// as they arrive, for at most `timeout` (`None`: no limit). For a
    /// session with no loop and no socket (`codeless run --wait`), whose
    /// process may block.
    pub(crate) fn wait(&mut self, job: &str, timeout: Option<Duration>) -> Result<Value, Error> {
        let number = known(&self.table, job)?;
        let deadline = timeout.map(|t| Instant::now() + t);
        loop {
            self.collect();
            let status = self.table.status(number).ok_or_else(|| not_found(job))?;
            if let Some(outcome) = outcome(&status) {
                return outcome;
            }
            let completion = match deadline {
                None => self.completions.recv().map_err(|_| timed_out(job)),
                Some(deadline) => self
                    .completions
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .map_err(|e| match e {
                        RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected => {
                            timed_out(job)
                        }
                    }),
            }?;
            self.apply(completion);
        }
    }
}

/// The number of the known job `job`, or 1001.
pub(crate) fn known(table: &Table, job: &str) -> Result<u64, Error> {
    number(job)
        .filter(|n| table.state(*n).is_some())
        .ok_or_else(|| not_found(job))
}

pub(crate) fn not_found(job: &str) -> Error {
    Error::not_found("job.not_found", format!("no job `{job}`")).with_data("job", job.into())
}

fn timed_out(job: &str) -> Error {
    Error::cancelled("job.timeout", format!("job `{job}` did not finish in time"))
        .with_data("job", job.into())
}

/// What waiting on a job with this status gives: its result, its
/// error, 1005 when it was cancelled; `None` while it runs.
pub(crate) fn outcome(status: &Status) -> Option<Result<Value, Error>> {
    let job = &status.job;
    match status.state {
        State::Running => None,
        State::Done => Some(Ok(status.result.clone().unwrap_or_default())),
        State::Error => Some(Err(status.error.clone().unwrap_or_else(|| {
            Error::internal("job.missing_error", format!("job `{job}` failed"))
        }))),
        State::Cancelled => Some(Err(Error::cancelled(
            "job.cancelled",
            format!("job `{job}` was cancelled"),
        )
        .with_data("job", job.as_str().into()))),
    }
}

/// Registers a job command. `start` runs on the main thread with the
/// checked parameters and returns the work, or an error that the
/// command returns instead of a handle; the work runs on a worker.
pub fn register<P, F, W>(
    registry: &mut Registry,
    spec: CommandSpec,
    start: F,
) -> Result<(), RegisterError>
where
    P: DeserializeOwned + JsonSchema,
    F: Fn(P) -> Result<W, Error> + Send + 'static,
    W: FnOnce(&Worker) -> Result<Value, Error> + Send + 'static,
{
    let command = spec.name().to_owned();
    registry.register_with_state(spec, move |jobs: &mut Jobs, params: P| {
        let work = start(params)?;
        Ok::<_, Error>(jobs.spawn(&command, Box::new(work)))
    })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Receiver;

    use codeless_command::Event;

    use super::*;

    const TIMEOUT: Duration = Duration::from_secs(20);

    /// A `Jobs` slot whose waker reports on the returned receiver, and
    /// a subscription to every event of its bus.
    fn jobs() -> (Jobs, Receiver<()>, Receiver<Event>) {
        let bus = Bus::new();
        let events = bus.subscribe("*");
        let mut jobs = Jobs::new(bus);
        let (woken, wakes) = mpsc::channel();
        jobs.set_waker(Box::new(move || {
            let _ = woken.send(());
        }));
        (jobs, wakes, events)
    }

    /// Work that reports one progress, then waits for `release` before
    /// it returns.
    fn reporting(release: Receiver<()>) -> Work {
        Box::new(move |worker: &Worker| {
            worker.progress(json!({"n": 1}));
            let _ = release.recv();
            Ok(json!({"done": true}))
        })
    }

    fn names(events: &Receiver<Event>) -> Vec<String> {
        events.try_iter().map(|event| event.name).collect()
    }

    #[test]
    fn collected_progress_runs_its_hook_on_the_collecting_thread_before_the_event() {
        let (mut jobs, wakes, events) = jobs();
        let events = Arc::new(Mutex::new(events));
        let (release, released) = mpsc::channel();
        let handle = jobs.spawn_collecting("test.collected", reporting(released));
        let number = number(&handle.job).unwrap();
        let ran: Arc<Mutex<Vec<(thread::ThreadId, Value, Vec<String>)>>> = Arc::default();
        let (seen, record) = (Arc::clone(&events), Arc::clone(&ran));
        jobs.on_progress(
            number,
            Box::new(move |progress| {
                let before = names(&seen.lock().unwrap());
                record
                    .lock()
                    .unwrap()
                    .push((thread::current().id(), progress.clone(), before));
            }),
        );

        wakes
            .recv_timeout(TIMEOUT)
            .expect("progress wakes the loop");
        assert_eq!(names(&events.lock().unwrap()), [] as [&str; 0]);
        jobs.collect();
        assert_eq!(
            *ran.lock().unwrap(),
            [(thread::current().id(), json!({"n": 1}), vec![])],
            "the hook ran here, before anything was published"
        );
        let published: Vec<(String, Value)> = events
            .lock()
            .unwrap()
            .try_iter()
            .map(|event| (event.name, event.data))
            .collect();
        assert_eq!(
            published,
            [(
                "test.progressed".to_owned(),
                json!({"job": handle.job, "progress": {"n": 1}})
            )]
        );

        release.send(()).unwrap();
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        jobs.collect();
        assert_eq!(
            names(&events.lock().unwrap()),
            ["job.finished", "test.finished"]
        );
        assert_eq!(ran.lock().unwrap().len(), 1);
    }

    #[test]
    fn waiting_applies_collected_progress_before_the_finished_events() {
        let (mut jobs, _wakes, events) = jobs();
        let (release, released) = mpsc::channel();
        let handle = jobs.spawn_collecting("test.collected", reporting(released));
        let ran: Arc<Mutex<Vec<Value>>> = Arc::default();
        let record = Arc::clone(&ran);
        jobs.on_progress(
            number(&handle.job).unwrap(),
            Box::new(move |progress| record.lock().unwrap().push(progress.clone())),
        );
        release.send(()).unwrap();
        assert_eq!(jobs.wait(&handle.job, None), Ok(json!({"done": true})));
        assert_eq!(*ran.lock().unwrap(), [json!({"n": 1})]);
        assert_eq!(
            names(&events),
            ["test.progressed", "job.finished", "test.finished"]
        );
    }

    #[test]
    fn progress_collected_after_a_cancel_is_dropped_unhooked_and_unpublished() {
        let (mut jobs, wakes, events) = jobs();
        let (release, released) = mpsc::channel();
        let handle = jobs.spawn_collecting("test.collected", reporting(released));
        let number = number(&handle.job).unwrap();
        let ran = Arc::new(Mutex::new(0));
        let record = Arc::clone(&ran);
        jobs.on_progress(number, Box::new(move |_| *record.lock().unwrap() += 1));
        wakes
            .recv_timeout(TIMEOUT)
            .expect("progress wakes the loop");
        jobs.cancel(number);
        release.send(()).unwrap();
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        jobs.collect();
        assert_eq!(*ran.lock().unwrap(), 0);
        assert_eq!(names(&events), ["job.finished", "test.finished"]);
    }
}
