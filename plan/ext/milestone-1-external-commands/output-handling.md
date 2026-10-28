# Handling output

As a script author
I want my command's output, exit status and standard error handled
predictably
so that a working script behaves the same whether it prints commands,
a status message, or nothing at all.

## Refinement

* `stdout = "commands"`: each output line is either a command string
  (the same syntax a key binding or `codeless ctl` accepts) or a
  JSON-RPC request object; each is dispatched in order, on the main
  thread, once the program has exited. A line that is neither valid
  JSON-RPC nor a parseable command string is reported as an error-level
  message and the remaining lines still run — one bad line does not
  stop the batch, per the milestone's design note. Results are
  discarded (a script that wants an answer uses `codeless ctl`); a
  request's `id` is ignored; an empty line is skipped.
* `stdout = "status"`: the whole of stdout, trimmed, is shown as a
  status-line message; it is never parsed as commands.
* `stdout = "ignore"`: stdout is discarded. It is still captured up to
  a bounded size internally for diagnostics, but never shown or
  executed.
* Exit status: a nonzero exit is reported as an error-level status
  message, distinct from a zero-exit `status`-mode message, regardless
  of the `stdout` mode. A `commands`-mode command that both exits
  nonzero and printed valid commands still runs those commands — the
  two are independent.
* Standard error is always shown as a message when non-empty,
  independent of `stdout`'s mode; it is the one channel that is never
  "ignored," so a script always has a way to report a problem.
* Applies to `async` and `filter`. A `foreground` command's streams are
  the terminal's while it runs, so there is nothing to capture: its
  stdout is treated as `ignore` whatever is declared, and only its exit
  status is reported.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The command-string parser: `codeless_command::parse_command_string`
    (`crates/codeless-command/src/string.rs`: method, `key=value`
    tokens, shell-like quoting, JSON values), the one `keys.feed` and
    `codeless ctl` use; a JSON-RPC request object is what
    `codeless_core::wire::handle_line` accepts. `codeless-ext` may use
    the first (it depends on `codeless-command`); the second is core's.
    The pure interpretation of a captured stdout into a list of
    `Line::Command(method, params) | Line::Request(Value) |
    Line::Invalid(text, why)` lives in `crates/codeless-ext/src/output.rs`.
  * Dispatching from a job's outcome on the main thread: today
    `Jobs::when_done(number, hook)` (`crates/codeless-core/src/jobs/mod.rs`)
    runs a `FnOnce()` with no access to the registry, wherever a
    completion is applied (`collect`, `apply`, `wait`), and the `job.*`
    handlers that call `collect` hold only the `Jobs` slot. The
    output's commands need the registry. The framework gains a
    follow-up: `Jobs::after(number, FnOnce(&mut Registry))`, kept with
    the job; `apply` moves a `done` job's follow-up to a ready list
    after publishing the job's events; `Session::collect_jobs` and
    `Session::wait_job` drain the ready list with the registry after
    the collection, and so does `Session::dispatch` after the command
    (for a `job.status` that collected on the way). This is
    `jobs/mod.rs` and `session.rs`, not the main loop. A follow-up
    runs with `Registry::dispatch`, so the depth guard
    (`MAX_DISPATCH_DEPTH`, 16) and the parameter checks apply to each
    line as to a socket request.
  * The job's result (user-commands): `{exit, stdout, stderr,
    truncated}`. This story adds to it what the output came to:
    `status` (the trimmed message, for `status` mode), `commands:
    {ran, failed: [{line, error}]}` (for `commands` mode); the
    result is what `--wait` prints and what `user.finished` carries
    (`Jobs::publish_finished` puts the `Status` with `result` in the
    event), so the status-line story needs no second channel.
  * The status message reaches a client through `user.finished`: the
    tui subscribes in-process as `crates/codeless-tui/src/reload.rs`
    does for `doc.reloaded` (status-line story). Program output is
    untrusted text; the tui's `status::clean` strips control and bidi
    characters from every message already, and a result in JSON goes
    through `wire::encode`. This story caps what is kept: stdout and
    stderr to 1 MiB each (`truncated: true` beyond), a `status`
    message to its first 4 KiB, a `commands` line longer than
    `MAX_REQUEST_LINE` (1 MiB) is `Invalid`.
  * Errors in a `commands` line are reported in the result's
    `commands.failed` and in the `user.finished` event; "an
    error-level message naming it" is that entry, which the status-line
    story shows.
* **What the story got wrong or left open.**
  * "Each is dispatched in order as it arrives" (streaming) would need
    the worker to reach the registry; lines are dispatched after the
    program exits, in order, on the main thread. A long-running
    `async` program that streams commands is not this milestone's
    (`codeless ctl` from the script is the way, and works today).
  * Where messages go was not said: they are the job's result and the
    `user.finished` event; the client draws them.
  * The nonzero-exit "error-level status message" and the stderr
    message are fields of the result (`exit`, `stderr`), not a channel
    of their own; the status-line story decides what the status line
    says of them.
  * A `commands` line that is a `user.*` command runs that command as
    a new job; a program whose output invokes itself loops at the
    speed of process spawning, like a shell script that calls itself.
    No guard here (question 14); the hooks story guards hooks.
  * The first criterion uses `nav.goto`, which needs a document and
    exists (`commands/nav.rs`); fine as written.
* **Files touched:** `crates/codeless-core/src/jobs/mod.rs`
  (follow-ups), `session.rs` (draining them),
  `commands/user_output.rs` (interpreting the streams into the
  result and the follow-up), `crates/codeless-ext/src/output.rs`
  (new), tests under `crates/codeless-core/tests/` (a `tests/jobs.rs`
  case for the follow-up) and `crates/codeless/tests/`,
  `docs/configuration.md` (the `stdout` values and the result shape).
* **Split roles:** none (`jobs/mod.rs` is not the main loop; nothing
  sanitising changes, the caps are new code).
* **Points 3 → 4**: the follow-up in the jobs framework is new to the
  story.
* **Model:** opus (the jobs framework, and program output reaching
  the dispatcher).

## Acceptance criteria

- [x] A `stdout = "commands"` fixture command that prints two valid
      command lines causes both to run, in the order printed (observed
      via two `nav.goto` calls landing at two locations in order), on
      the main thread after the job is collected (in-process over a
      `Runtime`, no sleeps); the result's `commands.ran` is 2.
- [x] A `stdout = "commands"` fixture that prints one invalid line
      between two valid ones still runs both valid lines; the result's
      `commands.failed` has one entry naming the line and why, and
      `user.finished` carries the same.
- [x] A `stdout = "commands"` line that is a JSON-RPC request object
      runs like a command string; its `id` is ignored and nothing is
      answered.
- [x] A `stdout = "status"` fixture command's trimmed stdout is the
      result's `status`, and is not dispatched as a command even when
      it happens to look like one (`nav.goto line=1` printed by a
      `status` command moves nothing).
- [x] A `stdout = "ignore"` fixture command's stdout produces no
      `status` and no dispatched command; the raw `stdout` is still in
      the result, cut at 1 MiB with `truncated: true` for a program
      that prints more.
- [x] A fixture command that exits 1 and writes to stderr has `exit` 1
      and the stderr text in the result regardless of its `stdout`
      mode, and a `commands`-mode command that exits 1 after printing a
      valid line still runs the line.
- [x] A `foreground` fixture declared `stdout = "commands"` runs no
      command from what it wrote to the terminal; its result has the
      exit status and empty streams.

## As built (2026-10-28)

* **Order of the follow-up and the finished events, changed.** The
  refinement published `user.finished` before the `commands` lines
  ran. As built, a `commands` job stays `running` until its follow-up
  has dispatched the lines on the main thread, and only then finishes
  and publishes: so `commands.failed` also lists lines the dispatcher
  refuses (unknown method, bad parameters), and `--wait` returns once
  the lines have run. `Jobs::wait` takes a deadline; `Session::wait_job`
  waits, runs follow-ups, and waits again. Accepted by the
  orchestrator.
* **Limit:** the follow-up runs all of a program's lines in one turn
  of the main loop. A program printing thousands of lines holds the
  loop longer than a frame. Not guarded; a question for Andreas.
* **The last criterion** (`foreground` declared `commands`) is proved
  by unit tests only (`user_output::tests::a_foreground_command_declared_commands_has_no_follow_up_and_only_its_exit`,
  `codeless-ext` `a_foreground_command_s_output_is_ignored_whatever_is_declared`),
  because foreground mode did not exist yet; foreground-mode carries
  the end-to-end check.

## Execution notes

* **Crates:** codeless-ext, codeless-core.
* **Commands:** none new.
* **Depends on:** user-commands.
* **Model:** opus.
