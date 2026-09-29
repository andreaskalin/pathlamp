# Jobs

As a script author
I want a long-running command to return a job handle at once and let
me wait for or cancel it
so that a slow operation, later in the project, never freezes the
whole session for everyone else connected to it.

## Refinement

* A worker pool separate from the main dispatch thread: a handler
  that would otherwise block longer than a frame starts work on a
  worker and returns `{"job":"j12","state":"running"}` immediately,
  per the Jobs section of `docs/command-api.md`. No milestone-2
  command needs to be a job yet, so this story adds one small
  synthetic long-running command, used only by its own tests, to
  exercise the mechanism honestly.
* `job.status job=j12` returns the job's state (`running`, `done`,
  `error`, `cancelled`); `job.list` lists known jobs; `job.cancel
  job=j12` requests cancellation; `job.wait job=j12 timeout_ms=5000`
  blocks the caller until the job finishes or the timeout elapses.
* Progress and completion are also published as events, named after
  the originating command (`search.progressed`/`search.finished` is
  the convention), so a subscriber need not poll `job.status`.
* Cancellation is cooperative: `job.cancel` sets a flag the worker
  checks; a job that respects it stops promptly and its terminal
  state is reported as error 1005 (cancelled or timed out).
* `--wait` on `codeless run` and `codeless ctl` is added here: given a
  job-handle result, it calls `job.wait` internally and prints the
  job's final result instead of the bare handle.
* The main dispatch loop is never blocked by a job: `job.wait` blocks
  only the calling connection's thread, which forwards to the main
  loop just to poll or register interest.

## Acceptance criteria

- [ ] Dispatching the synthetic job returns immediately with a `job`
      field and `state: "running"`, well before the work completes.
- [ ] `job.status` transitions from `running` to `done` once the work
      finishes, observed by polling in a test.
- [ ] `job.cancel` on an unfinished job makes `job.status` report
      `cancelled` promptly, and `job.wait` on it returns error 1005.
- [ ] `job.wait timeout_ms=...` set below the job's real duration
      returns before completion, reporting a timeout, not blocking.
- [ ] `codeless ctl --session t1 <synthetic-job-command> --wait`
      prints the job's final result, not a bare job handle.
- [ ] `job.list` includes the synthetic job while it runs; its
      post-completion behaviour (retained or dropped) is tested
      explicitly, whichever the implementation chooses.
- [ ] An unrelated command on another connection completes while the
      job is running, proving the main loop was not blocked.

## Execution notes

* **Crates:** codeless-core, codeless-rpc, codeless.
* **Commands:** job.status, job.cancel, job.wait, job.list.
* **Depends on:** session-state, socket-server, event-bus.
* **Model:** opus.
