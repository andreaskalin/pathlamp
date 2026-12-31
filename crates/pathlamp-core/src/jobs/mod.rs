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
//! so a session without a loop (`pathlamp run`) sees completions when
//! it asks.
//!
//! **What a finished job changes in the session.** A job whose result
//! belongs in a state slot (a document's symbols) leaves a hook with
//! [`Jobs::when_done`]. It runs on the main thread, wherever the job's
//! outcome is collected, before the job's `finished` events, and only
//! for a job that ends `done`: a cancelled or failed job's hook is
//! dropped unrun.
//!
//! **What a finished job does with the registry.** A hook needs only
//! what it captured; a job whose result is to be acted on with commands
//! (a user command's `commands` output) leaves a follow-up with
//! [`Jobs::after`]. Collecting cannot run it, since the `Jobs` slot
//! lives in the registry: a job that ends with a result and has a
//! follow-up stays `running` and is set aside, and [`follow_up`] runs
//! the follow-up with the registry, whose `dispatch` checks each command
//! as it checks a request, then finishes the job with the result the
//! follow-up returns, publishing its `finished` events. The session
//! calls it after collecting, after waiting and after every dispatch. A
//! cancelled or failed job's follow-up is dropped unrun, but one left with
//! [`Jobs::after_end`] runs for a job that failed too, and makes its
//! outcome.
//!
//! **A follow-up that waits.** One left with [`Jobs::after_steps`] may
//! stop before a job has ended whose outcome it needs, without holding the
//! loop: it returns [`Step::Waits`] with that job and what is left to do.
//! Its own job stays `running`, and [`follow_up`] goes on with it once the
//! job it waits for no longer runs, however that ended, in the turn that took
//! it in. Those that wait go on in their order among themselves, the one that
//! began to first; a follow-up whose own job is collected in the same turn
//! may run before them. When its own job is cancelled meanwhile, what is left
//! is dropped.
//!
//! **Progress collected like completion.** A worker's progress is
//! published from its own thread as it reports it, unless the job was
//! started with [`Jobs::spawn_collecting`]: its progress goes down the
//! same channel as its outcome, wakes the loop, and is published on the
//! main thread when collected, in the order the worker reported it and
//! before the job's `finished` events. A hook left with
//! [`Jobs::on_progress`] runs there first, with the progress, so what it
//! changes in the session is in place before a client hears the event.
//! Progress of a job that is no longer running is dropped.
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
use std::time::Instant;

use pathlamp_command::{Bus, CommandSpec, Error, RegisterError, Registry};
use pathlamp_platform::regular::with_time_of_its_own;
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

/// What a worker is given: the cancellation flag, and where to report
/// progress.
pub struct Worker {
    job: String,
    namespace: String,
    cancel: Arc<AtomicBool>,
    bus: Bus,
    /// Set for a job whose progress is collected.
    collected: Option<Collected>,
}

/// Where a job whose progress is collected sends it.
struct Collected {
    number: u64,
    sender: Sender<Report>,
    waker: Arc<Mutex<Option<Waker>>>,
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
    /// `progress`: at once, or for a job whose progress is collected,
    /// when the main thread collects it.
    pub fn progress(&self, progress: Value) {
        match &self.collected {
            None => {
                self.bus.publish(
                    &format!("{}.progressed", self.namespace),
                    json!({"job": self.job, "progress": progress}),
                );
            }
            Some(collected) => {
                let report = Report::Progress {
                    number: collected.number,
                    progress,
                };
                if collected.sender.send(report).is_ok() {
                    wake(&collected.waker);
                }
            }
        }
    }
}

/// The work a job command hands to its worker.
pub(crate) type Work = Box<dyn FnOnce(&Worker) -> Result<Value, Error> + Send>;

/// Called by a worker after it sends its outcome.
type Waker = Box<dyn Fn() + Send>;

/// What [`Jobs::when_done`] is given.
pub(crate) type Done = Box<dyn FnOnce() + Send>;

/// What [`Jobs::after`] is given: called on the main thread with the
/// registry and the job's result, it returns the result the job
/// finishes with.
pub(crate) type FollowUp = Box<dyn FnOnce(&mut Registry, Value) -> Value + Send>;

/// What a job came to.
pub(crate) type Outcome = Result<Value, Error>;

/// What [`Jobs::after_end`] is given: a [`FollowUp`] that is called with the
/// job's outcome, an error too, and returns the one the job finishes with.
pub(crate) type EndFollowUp = Box<dyn FnOnce(&mut Registry, Outcome) -> Outcome + Send>;

/// What [`Jobs::after_steps`] is given: a [`FollowUp`] that may wait for
/// another job on its way.
pub(crate) type StepFollowUp = Next<Value>;

/// A step of a follow-up, called on the main thread with the registry.
pub(crate) type Next<A> = Box<dyn FnOnce(&mut Registry, A) -> Step + Send>;

/// How far a follow-up has come.
pub(crate) enum Step {
    /// To its end: the outcome its job finishes with.
    Ended(Outcome),
    /// It goes on with `next` when the job `on` no longer runs.
    Waits { on: u64, next: Next<()> },
}

/// The follow-up of job `number`, which waits for the job `on`.
struct Waiting {
    number: u64,
    on: u64,
    next: Next<()>,
}

/// A follow-up that waits for its job to end.
struct Follow {
    run: Next<Outcome>,
    /// Whether it is run for a job that failed.
    failed_too: bool,
}

/// What [`Jobs::on_progress`] is given: called with each `progress`.
pub(crate) type Progressed = Box<dyn FnMut(&Value) + Send>;

/// What a worker sends down the channel: progress to collect, or its
/// outcome.
enum Report {
    Progress { number: u64, progress: Value },
    Done { number: u64, outcome: Outcome },
}

/// Calls the waker, if one is set.
fn wake(waker: &Mutex<Option<Waker>>) {
    if let Some(wake) = &*waker.lock().unwrap_or_else(|e| e.into_inner()) {
        wake();
    }
}

/// The session's jobs: the table, and the channel workers report on.
pub(crate) struct Jobs {
    table: Table,
    /// What to run when a job is collected `done`, by job number.
    done: HashMap<u64, Done>,
    /// What to run with each collected progress, by job number.
    progressed: HashMap<u64, Progressed>,
    /// What to run with the registry when a job ends, by job number.
    follow: HashMap<u64, Follow>,
    /// The jobs whose outcomes are in and whose follow-ups are to run,
    /// in the order collected.
    ready: Vec<(u64, Next<Outcome>, Outcome)>,
    /// The follow-ups that wait for another job, in the order they began to.
    waiting: Vec<Waiting>,
    completions: Receiver<Report>,
    sender: Sender<Report>,
    waker: Arc<Mutex<Option<Waker>>>,
    bus: Bus,
}

impl Jobs {
    pub(crate) fn new(bus: Bus) -> Self {
        let (sender, completions) = mpsc::channel();
        Jobs {
            table: Table::default(),
            done: HashMap::new(),
            progressed: HashMap::new(),
            follow: HashMap::new(),
            ready: Vec::new(),
            waiting: Vec::new(),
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

    /// A handle that calls the waker as it is set now or later, from any
    /// thread: for a source of wake-ups that is not a job (the change
    /// feed's tree watcher). Calls nothing while no waker is set.
    pub(crate) fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        let waker = Arc::clone(&self.waker);
        Arc::new(move || wake(&waker))
    }

    /// Whether a main loop serves this session: one has set the waker.
    /// A session without (`pathlamp run`) answers one caller, who may
    /// wait; a command in a session with a loop may not hold it up.
    pub(crate) fn has_loop(&self) -> bool {
        self.waker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    /// Starts `work` for a job of `command` on a worker thread.
    pub(crate) fn spawn(&mut self, command: &str, work: Work) -> Handle {
        let started = self.table.start(command);
        self.start(command, work, false, started)
    }

    /// [`spawn`](Jobs::spawn) for what a client shows: the job takes no
    /// other's place in the table ([`Table::start_own`]).
    pub(crate) fn spawn_own(&mut self, command: &str, work: Work) -> Handle {
        let started = self.table.start_own(command);
        self.start(command, work, false, started)
    }

    /// Somebody is told of the client's own job `number`.
    pub(crate) fn hand_out(&mut self, number: u64) {
        self.table.hand_out(number);
    }

    /// Starts `work` as [`spawn`](Jobs::spawn) does, but its progress is
    /// collected like its completion: published on the main thread,
    /// after the hook [`on_progress`](Jobs::on_progress) leaves.
    pub(crate) fn spawn_collecting(&mut self, command: &str, work: Work) -> Handle {
        let started = self.table.start(command);
        self.start(command, work, true, started)
    }

    fn start(
        &mut self,
        command: &str,
        work: Work,
        collecting: bool,
        (number, cancel): (u64, Arc<AtomicBool>),
    ) -> Handle {
        let worker = Worker {
            job: id(number),
            namespace: namespace(command).to_owned(),
            cancel,
            bus: self.bus.clone(),
            collected: collecting.then(|| Collected {
                number,
                sender: self.sender.clone(),
                waker: Arc::clone(&self.waker),
            }),
        };
        let sender = self.sender.clone();
        let waker = Arc::clone(&self.waker);
        thread::spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(|| work(&worker))).unwrap_or_else(|_| {
                Err(Error::internal("job.panicked", "the job's worker panicked"))
            });
            if sender.send(Report::Done { number, outcome }).is_ok() {
                wake(&waker);
            }
        });
        Handle {
            job: id(number),
            state: State::Running,
        }
    }

    /// Leaves `hook` to run on the main thread with each progress of
    /// the running job `number`, started with
    /// [`spawn_collecting`](Jobs::spawn_collecting), as it is collected
    /// and before it is published. It is dropped when the job finishes.
    pub(crate) fn on_progress(&mut self, number: u64, hook: Progressed) {
        self.progressed.insert(number, hook);
    }

    /// Leaves `hook` to run on the main thread when the outcome of the
    /// running job `number` is collected and the job is `done`.
    pub(crate) fn when_done(&mut self, number: u64, hook: Done) {
        self.done.insert(number, hook);
    }

    /// Leaves `follow` to run on the main thread with the registry when
    /// the running job `number` ends with a result; see [`follow_up`].
    pub(crate) fn after(&mut self, number: u64, follow: FollowUp) {
        self.after_steps(
            number,
            Box::new(|registry, result| Step::Ended(Ok(follow(registry, result)))),
        );
    }

    /// [`after`](Jobs::after) for a follow-up that may wait for other jobs.
    pub(crate) fn after_steps(&mut self, number: u64, follow: StepFollowUp) {
        let run: Next<Outcome> = Box::new(|registry, outcome| match outcome {
            Ok(result) => follow(registry, result),
            Err(error) => Step::Ended(Err(error)),
        });
        let failed_too = false;
        self.follow.insert(number, Follow { run, failed_too });
    }

    /// Leaves `run` to run on the main thread with the registry when the
    /// running job `number` ends by itself, with a result or an error; see
    /// [`follow_up`].
    pub(crate) fn after_end(&mut self, number: u64, run: EndFollowUp) {
        let run: Next<Outcome> = Box::new(|registry, outcome| Step::Ended(run(registry, outcome)));
        let failed_too = true;
        self.follow.insert(number, Follow { run, failed_too });
    }

    /// Cancels the running job `number`, publishing that it finished;
    /// a finished or unknown job is left as it is.
    pub(crate) fn cancel(&mut self, number: u64) {
        if let Ok(Some(status)) = self.table.cancel(number) {
            self.progressed.remove(&number);
            self.publish_finished(&status);
        }
    }

    /// Applies every outcome, and every collected progress, workers
    /// have reported.
    pub(crate) fn collect(&mut self) {
        self.collect_until(None);
    }

    /// [`collect`](Jobs::collect), but takes nothing more once `deadline`
    /// has passed and one report is applied: progress may come faster
    /// than it is applied.
    fn collect_until(&mut self, deadline: Option<Instant>) {
        while let Ok(report) = self.completions.try_recv() {
            self.apply(report);
            if deadline.is_some_and(passed) {
                return;
            }
        }
    }

    fn apply(&mut self, report: Report) {
        let (number, outcome) = match report {
            Report::Progress { number, progress } => return self.progressed(number, progress),
            Report::Done { number, outcome } => (number, outcome),
        };
        self.progressed.remove(&number);
        let running = self.table.state(number) == Some(State::Running);
        match self.follow.remove(&number) {
            Some(follow) if running && (outcome.is_ok() || follow.failed_too) => {
                self.ready.push((number, follow.run, outcome));
            }
            _ => self.finish(number, outcome),
        }
    }

    /// Records the outcome of job `number`, runs the hook left for it,
    /// and publishes that it finished; nothing when it had finished
    /// already.
    fn finish(&mut self, number: u64, outcome: Outcome) {
        let done = self.done.remove(&number);
        if let Some(status) = self.table.finish(number, outcome) {
            if let Some(hook) = done.filter(|_| status.state == State::Done) {
                hook();
            }
            self.publish_finished(&status);
        }
    }

    /// Runs the progress hook of job `number` with `progress` and
    /// publishes `<namespace>.progressed`, while the job runs.
    fn progressed(&mut self, number: u64, progress: Value) {
        let Some(status) = self
            .table
            .status(number)
            .filter(|status| status.state == State::Running)
        else {
            return;
        };
        if let Some(hook) = self.progressed.get_mut(&number) {
            hook(&progress);
        }
        let namespace = namespace(&status.command);
        self.bus.publish(
            &format!("{namespace}.progressed"),
            json!({"job": status.job, "progress": progress}),
        );
    }

    /// Publishes `job.finished` and `<namespace>.finished`.
    pub(crate) fn publish_finished(&self, status: &Status) {
        let namespace = namespace(&status.command);
        let data = serde_json::to_value(status).expect("a status serialises");
        self.bus.publish("job.finished", data.clone());
        self.bus.publish(&format!("{namespace}.finished"), data);
    }

    /// Whether [`follow_up`] may bring job `number` further, whose
    /// follow-up waits: the job it waits for has ended, or a follow-up is to
    /// run by which that may end.
    fn may_go_on(&self, number: u64) -> bool {
        let mut waiting = self.waiting.iter();
        waiting
            .find(|waiting| waiting.number == number)
            .is_some_and(|waiting| {
                !self.ready.is_empty() || self.table.state(waiting.on) != Some(State::Running)
            })
    }

    /// Takes the follow-ups out whose wait is over.
    fn take_waited(&mut self) -> Vec<Waiting> {
        let table = &self.table;
        let runs = |number| table.state(number) == Some(State::Running);
        let (still, over) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|waiting| runs(waiting.on) && runs(waiting.number));
        self.waiting = still;
        over
    }

    /// Waits on this thread for job `job` to finish, applying outcomes
    /// as they arrive, until `deadline` (`None`: no limit), and returns
    /// what `job.wait` would. `None` when the job's outcome is in and its
    /// follow-up is to run: the caller runs [`follow_up`] and waits
    /// again. For a session with no loop and no socket
    /// (`pathlamp run --wait`), whose process may block.
    pub(crate) fn wait(
        &mut self,
        job: &str,
        deadline: Option<Instant>,
    ) -> Option<Result<Value, Error>> {
        let number = match known(&self.table, job) {
            Ok(number) => number,
            Err(error) => return Some(Err(error)),
        };
        loop {
            self.collect_until(deadline);
            if self.ready.iter().any(|(ready, ..)| *ready == number) || self.may_go_on(number) {
                return None;
            }
            let Some(status) = self.table.status(number) else {
                return Some(Err(not_found(job)));
            };
            if let Some(outcome) = outcome(&status) {
                return Some(outcome);
            }
            if deadline.is_some_and(passed) {
                return Some(Err(timed_out(job)));
            }
            let report = match deadline {
                None => self.completions.recv().map_err(|_| timed_out(job)),
                Some(deadline) => self
                    .completions
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .map_err(|e| match e {
                        RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected => {
                            timed_out(job)
                        }
                    }),
            };
            match report {
                Ok(report) => self.apply(report),
                Err(error) => return Some(Err(error)),
            }
        }
    }
}

fn passed(deadline: Instant) -> bool {
    Instant::now() >= deadline
}

/// The namespace a job of `command` publishes its `progressed` and
/// `finished` events in: the command's own (`sym` for `sym.index`). A
/// hook's job (`hook:doc.opened`) runs a user command's declaration, and
/// is a user command's: `user.finished`, its `command` naming the hook.
fn namespace(command: &str) -> &str {
    if command.starts_with(pathlamp_ext::hooks::JOB_PREFIX) {
        return pathlamp_ext::NAMESPACE;
    }
    command.split('.').next().unwrap_or(command)
}

/// Runs the follow-ups of the jobs whose outcomes are in, with
/// `registry`, then finishes those jobs, and goes on with those that waited
/// for a job that has ended. Returns whether any ran.
/// A follow-up that starts another job with a follow-up leaves it for a
/// later call; a job cancelled while its follow-up waited has it
/// dropped unrun.
pub(crate) fn follow_up(registry: &mut Registry) -> bool {
    let Some(jobs) = registry.state_mut::<Jobs>() else {
        return false;
    };
    let ready = std::mem::take(&mut jobs.ready);
    let mut ran = false;
    for (number, follow, outcome) in ready {
        ran |= run_step(registry, number, |registry| follow(registry, outcome));
    }
    loop {
        let jobs = registry.state_mut::<Jobs>();
        let over = jobs.map(Jobs::take_waited).unwrap_or_default();
        if over.is_empty() {
            return ran;
        }
        for Waiting { number, next, .. } in over {
            ran |= run_step(registry, number, |registry| next(registry, ()));
        }
    }
}

/// Runs a `step` of the follow-up of job `number`, and finishes the job if
/// that was the last. Whether it ran: a job that was cancelled has its
/// follow-up dropped.
fn run_step(
    registry: &mut Registry,
    number: u64,
    step: impl FnOnce(&mut Registry) -> Step,
) -> bool {
    let running = registry
        .state::<Jobs>()
        .and_then(|jobs| jobs.table.state(number))
        == Some(State::Running);
    if !running {
        if let Some(jobs) = registry.state_mut::<Jobs>() {
            jobs.done.remove(&number);
        }
        return false;
    }
    let step = with_time_of_its_own(|| step(registry));
    if let Some(jobs) = registry.state_mut::<Jobs>() {
        match step {
            Step::Ended(outcome) => jobs.finish(number, outcome),
            Step::Waits { on, next } => jobs.waiting.push(Waiting { number, on, next }),
        }
    }
    true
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
    use std::time::Duration;

    use pathlamp_command::Event;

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
        // Where each run of the hook ran, its progress, and the events
        // published before it.
        type Runs = Vec<(thread::ThreadId, Value, Vec<String>)>;
        let ran: Arc<Mutex<Runs>> = Arc::default();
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
        assert_eq!(
            jobs.wait(&handle.job, None),
            Some(Ok(json!({"done": true})))
        );
        assert_eq!(*ran.lock().unwrap(), [json!({"n": 1})]);
        assert_eq!(
            names(&events),
            ["test.progressed", "job.finished", "test.finished"]
        );
    }

    #[test]
    fn a_job_that_has_ended_is_told_as_ended_also_when_the_deadline_has_passed() {
        let (mut jobs, wakes, _events) = jobs();
        let handle = jobs.spawn("test.ended", Box::new(|_| Ok(json!({"done": true}))));
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        assert_eq!(
            jobs.wait(&handle.job, Some(Instant::now())),
            Some(Ok(json!({"done": true})))
        );
    }

    /// Progress comes faster than it is applied: the limit holds, and the
    /// job goes on. Every report is applied for at least a millisecond, so
    /// that applying all of them takes far longer than the limit.
    #[test]
    fn waiting_keeps_its_limit_while_progress_comes_faster_than_it_is_applied() {
        let (mut jobs, _wakes, _events) = jobs();
        let handle = jobs.spawn_collecting(
            "test.collected",
            Box::new(|worker: &Worker| {
                for n in 0..2000 {
                    worker.progress(json!({"n": n}));
                }
                Ok(json!({"done": true}))
            }),
        );
        let number = number(&handle.job).unwrap();
        jobs.on_progress(
            number,
            Box::new(|_| thread::sleep(Duration::from_millis(1))),
        );
        let deadline = Instant::now() + Duration::from_millis(100);
        let waited = jobs.wait(&handle.job, Some(deadline));
        assert_eq!(waited, Some(Err(timed_out(&handle.job))));
        assert_eq!(jobs.table.state(number), Some(State::Running));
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

    /// How often `test.count` ran.
    #[derive(Default)]
    struct Counted(u32);

    #[derive(serde::Deserialize, JsonSchema)]
    struct NoParams {}

    /// A registry with the jobs slot, `test.count`, and a subscription
    /// to every event; jobs' workers wake the returned receiver.
    fn registry() -> (Registry, Receiver<()>, Receiver<Event>) {
        let mut registry = Registry::new();
        let events = registry.bus().subscribe("*");
        let mut jobs = Jobs::new(registry.bus().clone());
        let (woken, wakes) = mpsc::channel();
        jobs.set_waker(Box::new(move || {
            let _ = woken.send(());
        }));
        registry.insert_state(jobs).unwrap();
        registry.insert_state(Counted::default()).unwrap();
        registry
            .register_with_state(
                CommandSpec::new(
                    "test.count",
                    pathlamp_command::Layer::Primitive,
                    pathlamp_command::Stability::Internal,
                    "Counts.",
                ),
                |counted: &mut Counted, _: NoParams| {
                    counted.0 += 1;
                    Ok::<_, Error>(json!({"count": counted.0}))
                },
            )
            .unwrap();
        (registry, wakes, events)
    }

    fn slot(registry: &mut Registry) -> &mut Jobs {
        registry.state_mut::<Jobs>().unwrap()
    }

    fn state_of(registry: &mut Registry, job: &str) -> State {
        slot(registry).table().state(number(job).unwrap()).unwrap()
    }

    /// Leaves a follow-up on `job` that records the events published
    /// before it, dispatches `test.count`, and adds `followed` to the
    /// result. Returns what it recorded.
    fn follow(
        registry: &mut Registry,
        job: &str,
        events: Arc<Mutex<Receiver<Event>>>,
    ) -> Arc<Mutex<Vec<Vec<String>>>> {
        let ran: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
        let record = Arc::clone(&ran);
        slot(registry).after(
            number(job).unwrap(),
            Box::new(move |registry: &mut Registry, mut result: Value| {
                record.lock().unwrap().push(names(&events.lock().unwrap()));
                let counted = registry.dispatch("test.count", Value::Null).unwrap();
                result["followed"] = counted;
                result
            }),
        );
        ran
    }

    #[test]
    fn a_follow_up_runs_with_the_registry_before_the_finished_events_and_makes_the_result() {
        let (mut registry, wakes, events) = registry();
        let events = Arc::new(Mutex::new(events));
        let handle = slot(&mut registry).spawn("test.followed", Box::new(|_| Ok(json!({"n": 1}))));
        let ran = follow(&mut registry, &handle.job, Arc::clone(&events));
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");

        slot(&mut registry).collect();
        assert_eq!(ran.lock().unwrap().len(), 0, "not run by collecting");
        assert_eq!(state_of(&mut registry, &handle.job), State::Running);
        assert_eq!(names(&events.lock().unwrap()), [] as [&str; 0]);

        assert!(follow_up(&mut registry));
        assert_eq!(*ran.lock().unwrap(), [Vec::<String>::new()]);
        assert_eq!(registry.state::<Counted>().unwrap().0, 1);
        let result = json!({"n": 1, "followed": {"count": 1}});
        let published: Vec<(String, Value)> = events
            .lock()
            .unwrap()
            .try_iter()
            .map(|event| (event.name, event.data["result"].clone()))
            .collect();
        assert_eq!(
            published,
            [
                ("job.finished".to_owned(), result.clone()),
                ("test.finished".to_owned(), result.clone())
            ]
        );
        let status = slot(&mut registry)
            .table()
            .status(number(&handle.job).unwrap())
            .unwrap();
        assert_eq!((status.state, status.result), (State::Done, Some(result)));
        assert!(!follow_up(&mut registry), "a follow-up runs once");
    }

    #[test]
    fn a_failed_job_s_follow_up_is_dropped_unrun() {
        let (mut registry, wakes, events) = registry();
        let events = Arc::new(Mutex::new(events));
        let handle = slot(&mut registry).spawn(
            "test.followed",
            Box::new(|_| Err(Error::not_found("test.failed", "failed"))),
        );
        let ran = follow(&mut registry, &handle.job, Arc::clone(&events));
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        slot(&mut registry).collect();
        assert_eq!(state_of(&mut registry, &handle.job), State::Error);
        assert!(!follow_up(&mut registry));
        assert_eq!(ran.lock().unwrap().len(), 0);
        assert_eq!(
            names(&events.lock().unwrap()),
            ["job.finished", "test.finished"]
        );
    }

    #[test]
    fn a_follow_up_of_the_end_runs_for_a_failed_job_which_runs_until_then() {
        let (mut registry, wakes, events) = registry();
        let handle = slot(&mut registry).spawn(
            "test.followed",
            Box::new(|_| Err(Error::not_found("test.failed", "failed"))),
        );
        let ran: Arc<Mutex<Vec<bool>>> = Arc::default();
        let record = Arc::clone(&ran);
        slot(&mut registry).after_end(
            number(&handle.job).unwrap(),
            Box::new(move |registry, outcome| {
                record.lock().unwrap().push(outcome.is_err());
                registry.dispatch("test.count", Value::Null).unwrap();
                outcome
            }),
        );
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        slot(&mut registry).collect();
        assert_eq!(state_of(&mut registry, &handle.job), State::Running);
        assert_eq!(names(&events), [] as [&str; 0]);
        assert!(follow_up(&mut registry));
        assert_eq!(*ran.lock().unwrap(), [true]);
        assert_eq!(registry.state::<Counted>().unwrap().0, 1);
        assert_eq!(state_of(&mut registry, &handle.job), State::Error);
        assert_eq!(names(&events), ["job.finished", "test.finished"]);
    }

    #[test]
    fn a_job_cancelled_before_its_follow_up_runs_drops_it_unrun() {
        let (mut registry, wakes, events) = registry();
        let events = Arc::new(Mutex::new(events));
        let handle = slot(&mut registry).spawn("test.followed", Box::new(|_| Ok(json!({}))));
        let ran = follow(&mut registry, &handle.job, Arc::clone(&events));
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        slot(&mut registry).collect();
        slot(&mut registry).cancel(number(&handle.job).unwrap());
        assert!(!follow_up(&mut registry));
        assert_eq!(ran.lock().unwrap().len(), 0);
        assert_eq!(state_of(&mut registry, &handle.job), State::Cancelled);
        assert_eq!(
            names(&events.lock().unwrap()),
            ["job.finished", "test.finished"]
        );
    }

    #[test]
    fn waiting_returns_when_the_follow_up_is_ready_and_the_result_after_it_ran() {
        let (mut registry, _wakes, events) = registry();
        let events = Arc::new(Mutex::new(events));
        let handle = slot(&mut registry).spawn("test.followed", Box::new(|_| Ok(json!({"n": 1}))));
        let ran = follow(&mut registry, &handle.job, Arc::clone(&events));
        assert_eq!(slot(&mut registry).wait(&handle.job, None), None);
        assert_eq!(ran.lock().unwrap().len(), 0);
        assert!(follow_up(&mut registry));
        assert_eq!(
            slot(&mut registry).wait(&handle.job, None),
            Some(Ok(json!({"n": 1, "followed": {"count": 1}})))
        );
    }

    #[test]
    fn a_follow_up_that_starts_a_job_with_a_follow_up_leaves_it_for_later() {
        let (mut registry, wakes, _events) = registry();
        let handle = slot(&mut registry).spawn("test.first", Box::new(|_| Ok(json!({}))));
        let second: Arc<Mutex<Option<String>>> = Arc::default();
        let started = Arc::clone(&second);
        slot(&mut registry).after(
            number(&handle.job).unwrap(),
            Box::new(move |registry: &mut Registry, result: Value| {
                let jobs = registry.state_mut::<Jobs>().unwrap();
                let next = jobs.spawn("test.second", Box::new(|_| Ok(json!({}))));
                jobs.after(number(&next.job).unwrap(), Box::new(|_, r| r));
                *started.lock().unwrap() = Some(next.job);
                result
            }),
        );
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        slot(&mut registry).collect();
        assert!(follow_up(&mut registry));
        let next = second.lock().unwrap().clone().unwrap();
        assert_eq!(state_of(&mut registry, &next), State::Running);
        wakes
            .recv_timeout(TIMEOUT)
            .expect("completion wakes the loop");
        slot(&mut registry).collect();
        assert!(follow_up(&mut registry));
        assert_eq!(state_of(&mut registry, &next), State::Done);
    }
}
