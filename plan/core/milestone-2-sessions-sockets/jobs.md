# Jobs

As a script author
I want a long-running command to return a job handle at once and let
me wait for or cancel it
so that a slow operation, later in the project, never freezes the
whole session for everyone else connected to it.

## Refinement

* A worker pool separate from the main thread: a handler that would
  block longer than a frame starts work on a worker and returns
  `{"job":"j12","state":"running"}` at once
  (`docs/command-api.md`, Jobs). No shipped command is a job yet. The
  long-running command used by the tests is registered by the tests
  through `Session::with_extensions` and never shipped (P19), so it is
  not in `rpc.discover` of the binary.
* `job.status job=j12` returns the state (`running`, `done`, `error`,
  `cancelled`); `job.list` lists known jobs; `job.cancel job=j12`
  requests cancellation; `job.wait job=j12 timeout_ms=5000` returns the
  job's result.
* `job.wait` waits in the connection thread on the job's completion
  event (P19), never in the main loop, which sees no wait at all. The
  worker posts completion to the main loop and to the bus; the
  connection thread watches the bus. Because the dispatcher has no
  deferred replies, `job.wait` is handled by `codeless-rpc` like
  `events.*`, and registered for `rpc.discover`; without a socket it is
  answered in-process by polling `job.status` (see `--wait`).
* Progress and completion are also events named after the command
  (`search.progressed`, `search.finished`).
* Cancellation is cooperative: `job.cancel` sets a flag the worker
  checks. A cancelled job and a `job.wait` timeout are both error 1005.
* A finished job is kept until a hundred newer jobs have finished (P19).
* `--wait` on `codeless ctl` and `codeless run` calls `job.wait` on a
  job-handle result and prints the final result instead of the handle.
  Under `run` the transient core waits in-process.
* If this story proves larger than 8 points, split into "job registry:
  status, list, cancel" and "wait and --wait".

## Acceptance criteria

- [ ] The test job returns at once with a `job` field and `state:
      "running"`, well before the work completes.
- [ ] `job.status` goes from `running` to `done`, observed by polling.
- [ ] `job.cancel` on an unfinished job makes `job.status` report
      `cancelled` promptly, and `job.wait` on it returns 1005.
- [ ] `job.wait timeout_ms=...` below the job's duration returns 1005
      before completion, without blocking.
- [ ] `codeless ctl --session t1 <test-job> --wait` prints the final
      result, not the handle; `codeless run <test-job> --wait` does the
      same.
- [ ] `job.list` includes the job while it runs and after it finishes;
      the hundred-and-first newer finished job drops it.
- [ ] An unrelated command on another connection completes while the
      job runs and while another connection is in `job.wait`.
- [ ] The test job is not registered in the shipped binary
      (`codeless run rpc.discover` does not list it).

## Execution notes

* **Crates:** codeless-core, codeless-rpc, codeless-tui (the loop
  receives completion), codeless.
* **Commands:** job.status, job.cancel, job.wait, job.list.
* **Depends on:** session-state, event-bus, events-over-socket.
* **Model:** opus.
