# Filter mode

As a script author
I want a filter mode for my declared commands
so that a quick transform is bounded by a timeout I choose, and a slow
or stuck script can never freeze codeless.

## Refinement

* `filter`: the external process still runs on a worker thread, exactly
  like any job (`docs/architecture.md`, Process model: "no command may
  block the main loop for longer than a frame"). "The UI waits, up to
  timeout" (`docs/command-api.md`) means the *calling context* — the
  prompt, or the `codeless ctl`/`codeless run` call with `--wait` —
  gets the result when the job finishes or the timeout elapses, while
  the main loop keeps rendering and accepting other input. A key
  binding gets the job handle, and the output is applied when the job
  is collected (output-handling). This reconciles the two descriptions
  and is this story's central design decision.
* A `filter` command that exceeds its `timeout` is killed (its whole
  process group, so it cannot leave orphans) and the invocation fails
  with error 1005, per the milestone's design note. The UI is never
  left waiting past the configured timeout, however long the process
  actually runs.
* `timeout` is required for a `filter` command: a declaration without
  one is a configuration issue and is not registered. For `async` and
  `foreground` it is optional and, when given, the same safety net.
* Out of scope: `foreground` (the next story), and queuing the keys
  typed while a filter runs (`docs/command-api.md`: "input typed
  meanwhile is queued"), which is the client's and waits for a tui
  story (question 5 of the milestone).

## Adjusted (2026-10-18, against the code)

The story filter-and-foreground (5 pts) is split in two: this one and
foreground-mode. They share nothing but the `mode` branch in
`commands/user.rs`, and the foreground half needs the terminal
lifecycle, the input thread and a PTY test, which the filter half does
not.

* **What exists and is reused.**
  * The job, the handler and `spawn::run` from user-commands. The
    timeout is a `wait_timeout(duration)` on the platform handle, and
    the kill is `spawn::kill_group` (SIGTERM to the child's process
    group, then SIGKILL after a grace of 500 ms, through
    `signals::send_to_group`), both added to
    `crates/codeless-platform/src/spawn.rs`. The child is in its own
    process group already (`start` does the same), so killing the
    group never touches codeless's own.
  * Cancellation: `Worker::is_cancelled` (`jobs/mod.rs`); the worker
    waits in slices (`wait_timeout` of at most 50 ms at a time) so
    that `job.cancel` kills the program too, as it stops a search.
  * `--wait`: `codeless ctl --wait` follows the handle with `job.wait`
    on the connection thread (`crates/codeless-rpc/src/wait.rs`);
    `codeless run --wait` waits in the process (`Session::wait_job`).
    Both exist; nothing to add.
  * Timeout and cancellation are both 1005 (P19): `Error::cancelled`
    with kind `user.timeout` and `data.timeout` the configured value.
  * The duration format (`"200ms"`, `"2s"`, `"1m"`; an integer and a
    unit, no spaces) is a pure parser in `codeless-ext`
    (`crates/codeless-ext/src/duration.rs`), used by `declare.rs` at
    load; a malformed value is an issue with its line.
  * The in-process loop test: `crates/codeless-core/tests/jobs.rs`
    runs a `Runtime` over a fake front end and a gated job without
    sleeping; the concurrency criterion follows that shape, with the
    fixture program the gate (it waits on a file the test creates).
* **What the story got wrong or left open.**
  * "The calling context — the key binding — does not proceed until
    the job finishes" cannot hold: a key is dispatched on the main
    loop, which may not wait. A key gets the handle; the output is
    applied when the job is collected, in the turn `Event::JobFinished`
    arrives. The refinement says so now.
  * `timeout` was given no default. The track README calls the filter
    timeout mandatory; the contract's example has `timeout = "5s"`
    and says nothing of a default. The refinement makes it required
    for `filter`, optional elsewhere (question 6).
  * The first criterion's "well under 2s of wall time" is a timing
    assertion; it stays, with a bound (one second) that a loaded
    runner meets, and is joined by the check that the process is gone
    (its pid no longer exists) once the 1005 is reported, which is
    the property that matters.
* **Files touched:** `crates/codeless-platform/src/spawn.rs`
  (`wait_timeout`, `kill_group`), `crates/codeless-ext/src/duration.rs`
  (new), `crates/codeless-ext/src/declare.rs` (the required timeout),
  `crates/codeless-core/src/commands/user.rs` (the `filter` branch),
  tests under `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `docs/configuration.md` (the mode table's
  `filter` row and the timeout format).
* **Split roles:** none.
* **Points:** 3 (of the 5 the joint story had).
* **Model:** sonnet.

## Acceptance criteria

- [x] `codeless ctl user.slow_filter --wait` for a fixture `filter`
      command configured with `timeout = "200ms"` whose script sleeps
      2s returns error 1005 (`user.timeout`) within one second of wall
      time, and the script's process (and the child it forked) no
      longer exists when the error has been reported.
- [x] A `filter` command that finishes inside its timeout returns its
      result normally through `--wait`, and the main loop is shown to
      keep processing a concurrent event during the wait: in-process,
      a `Runtime` dispatches another command while the fixture blocks
      on a gate (no sleeps), so the job/main-loop separation is
      exercised directly, not just timed.
- [x] `job.cancel` on a running `filter` job kills the program and
      waiting on the job is 1005 (`job.cancelled`).
- [x] A `filter` declaration without `timeout`, or with a value that
      is not an integer followed by `ms`, `s` or `m`, is a configuration
      issue naming the file and the line, and the command is not
      registered; `timeout = "2s"` on an `async` command is accepted
      and kills it the same way.

## As built (2026-10-28)

* `job.cancel` and an optional `timeout` end an `async` program the
  same way as a `filter` one (`kill_group`: SIGTERM to its group,
  500 ms, then SIGKILL to the group, so what it forked ends too).
  Before this story `job.cancel` left an `async` program running.
* A filter's result goes through output-handling's interpretation
  (`output.result`), merged by the orchestrator.
* `"0s"` and other zero durations are refused.
* Known limit: the final SIGKILL goes to the group by number even
  after the program ended by itself; if every member is gone, a
  group with the same number could in a rare race belong to another
  program of the reader's. Not guarded.

## Execution notes

* **Crates:** codeless-ext, codeless-platform, codeless-core.
* **Commands:** none new (extends the mode handling of `user.*`
  commands already registered by `user-commands`).
* **Depends on:** user-commands.
* **Model:** sonnet.
