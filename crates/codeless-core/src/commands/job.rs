//! `job.*`: the session's jobs (`docs/command-api.md`, Jobs).
//!
//! `job.wait` is answered by the socket server on the connection thread
//! (`docs/decisions.md`, P19, P20), which waits on `job.finished` and
//! never holds up the loop. Registered here so that `rpc.discover`
//! lists it; a call that reaches the dispatcher answers at once: the
//! outcome of a finished job, and 1004 for a running one, since only a
//! connection thread or a process with no loop (`codeless run --wait`)
//! may wait.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::jobs::{self, Jobs, State, Status, known, not_found, outcome};

/// `job.status` and `job.cancel` name the job.
#[derive(Deserialize, JsonSchema)]
struct JobParams {
    /// The job's id, as its handle gave it: `j12`.
    job: String,
}

/// `job.wait` names the job and how long to wait.
#[derive(Deserialize, JsonSchema)]
struct WaitParams {
    /// The job's id, as its handle gave it: `j12`.
    job: String,
    /// How long to wait, in milliseconds; omit to wait until it
    /// finishes. Running out of time is 1005 (`job.timeout`).
    #[allow(dead_code)]
    timeout_ms: Option<u64>,
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// One entry of `job.list`.
#[derive(Serialize, JsonSchema)]
struct Listed {
    /// The job's id.
    job: String,
    /// The command that started it.
    command: String,
    /// `running`, `done`, `error` or `cancelled`.
    state: State,
}

#[derive(Serialize, JsonSchema)]
struct ListResult {
    /// Running jobs and the finished jobs still kept, oldest first.
    jobs: Vec<Listed>,
}

/// The status of a known job.
fn status(jobs: &Jobs, job: &str) -> Result<Status, Error> {
    let number = known(jobs.table(), job)?;
    jobs.table().status(number).ok_or_else(|| not_found(job))
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Jobs::new(registry.bus().clone()))?;
    registry.register_with_state(
        CommandSpec::new(
            "job.status",
            Layer::Session,
            Stability::Unstable,
            "Reports a job: its command, its state (`running`, `done`, \
             `error`, `cancelled`), and its result or error once finished. \
             An unknown job is 1001.",
        ),
        |jobs: &mut Jobs, p: JobParams| {
            jobs.collect();
            status(jobs, &p.job)
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "job.cancel",
            Layer::Session,
            Stability::Unstable,
            "Cancels a running job: it is `cancelled` at once, its worker is \
             asked to stop, and waiting on it is 1005. A finished job is left \
             as it is. Returns the job's status.",
        ),
        |jobs: &mut Jobs, p: JobParams| {
            jobs.collect();
            let number = known(jobs.table(), &p.job)?;
            let cancelled = jobs
                .table_mut()
                .cancel(number)
                .map_err(|()| not_found(&p.job))?;
            if let Some(status) = cancelled {
                jobs.publish_finished(&status);
            }
            status(jobs, &p.job)
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "job.list",
            Layer::Session,
            Stability::Unstable,
            "Lists the running jobs and the finished ones still kept: a \
             finished job is kept until a hundred newer jobs have finished.",
        ),
        |jobs: &mut Jobs, _: NoParams| {
            jobs.collect();
            Ok::<_, Error>(ListResult {
                jobs: jobs
                    .table()
                    .list()
                    .map(|(number, command, state)| Listed {
                        job: jobs::id(number),
                        command: command.to_owned(),
                        state,
                    })
                    .collect(),
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "job.wait",
            Layer::Session,
            Stability::Unstable,
            "Waits for a job and returns its result; its error if it failed; \
             1005 if it was cancelled (`job.cancelled`) or `timeout_ms` ran \
             out (`job.timeout`). On a socket the connection waits, and the \
             session goes on serving everyone else. Elsewhere a running job \
             is 1004: use `--wait` on `codeless run` or `codeless ctl`.",
        ),
        |jobs: &mut Jobs, p: WaitParams| {
            jobs.collect();
            let status = status(jobs, &p.job)?;
            outcome(&status).unwrap_or_else(|| {
                Err(Error::unavailable(
                    "job.no_connection",
                    format!(
                        "job `{}` is running; job.wait needs a socket connection to wait on",
                        p.job
                    ),
                ))
            })
        },
    )
}
