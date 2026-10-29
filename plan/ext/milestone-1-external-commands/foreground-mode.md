# Foreground mode

As a script author
I want a foreground mode for my declared commands
so that an interactive program like an editor can take the terminal
over cleanly and give it back.

## Refinement

* `foreground`: codeless gives the terminal back through the terminal
  track's single restore routine (`docs/architecture.md`, Terminal:
  "one restore routine serves quit, panic, SIGTERM, SIGHUP and
  suspend"), stops reading keys, runs the program with inherited stdio
  on the terminal, waits for it to exit, then takes the terminal back
  through the same take-over as `enter` and issues a full redraw. This
  story calls those existing routines; it does not add a second one.
* While the program runs the main loop is held, as it is while codeless
  is stopped by `term.suspend`: the reader is in the program, not in
  codeless. Socket requests queue and are answered afterwards;
  `job.wait` on a connection thread keeps working. This is the one
  command that holds the loop, by contract ("codeless leaves the
  terminal to the program"), and the milestone records it as such.
* The terminal is the client's: the core has no terminal (hard rule),
  so the release and the take-over are a handoff the viewer installs
  in a slot the core provides. With nothing installed (a headless
  session, `codeless run`) the program simply inherits codeless's
  standard streams.
* A `foreground` command's `timeout`, when configured, still applies
  as a safety net — a hung program is killed and the terminal taken
  back after `timeout`, though the common case is a program the reader
  closes normally. Without a timeout it runs until it exits.
* Out of scope: signals arriving while a `foreground` child holds the
  terminal (for example the reader suspending the child with its own
  Ctrl-Z). This story assumes the child runs to a normal exit or is
  killed by the timeout. It does ignore SIGINT and SIGQUIT in codeless
  while the child runs, as `system(3)` does, so that Ctrl-C meant for
  the program does not end codeless.

## Adjusted (2026-10-18, against the code)

Split out of filter-and-foreground; see filter-mode.

* **What exists and is reused.**
  * The lifecycle: `codeless_term::lifecycle::leave()` and `enter()`
    (`crates/codeless-term/src/lifecycle.rs`) are public; `restore`
    and `take_over` behind them are the one routine each. `leave`
    turns mouse reporting and bracketed paste off, resets attributes,
    leaves the alternate screen, shows the cursor, ends raw mode;
    `enter` does the reverse and re-asserts every mode (`take_over`
    disables and enables raw mode so crossterm's cached state cannot
    skip it). `suspend::suspend` (`suspend.rs`) is the model for a
    give-back followed by a take-over, and `suspend::resume` shows the
    take-over's tail: clear the screen, read the size again, redraw in
    full. The viewer's redraw is `Viewing::redraw_on_resume`
    (`crates/codeless-tui/src/front_end.rs`): it sends
    `Event::Resize` and `Event::Resumed` to the loop, which then
    presents in full; the handoff sends the same two events after the
    take-over.
  * Signals: `codeless_platform::signals` has `listen`, `send`,
    `send_to_group`, `job_control`; it gains an `ignore_while` (or a
    guard type) that sets SIGINT and SIGQUIT to ignored and restores
    them on drop, Unix only, as `system(3)` does. The child must *not*
    get a process group of its own here, unlike `async` and `filter`:
    it stays in codeless's group, which is the terminal's foreground
    group, so that it may read the terminal and receive its signals.
    `spawn::run` therefore takes "own group" as a choice (user-commands
    gives it the parameter). Killing on timeout is `signals::send(pid,
    Term)` then `Kill`, the pid only.
  * The input thread: `codeless_term::input::Reader::open`
    (`crates/codeless-term/src/input/mod.rs`) starts a thread that
    blocks in `read()` on `/dev/tty` and sends chunks to the loop's
    input thread (`crates/codeless-tui/src/input.rs::spawn`). While the
    child runs it would take the keys meant for the child, and a
    blocked `read` cannot be interrupted. The reader needs a pause:
    the device thread waits for readability with a timeout
    (`codeless_platform::tty::wait_readable(fd, timeout)`, `poll(2)`
    on Unix, new) and checks a pause flag between waits; `input::pause()`
    sets the flag and returns once the thread has acknowledged it (a
    condvar), `input::resume()` clears it. Bytes already decoded stay
    queued for the loop. This is the hard part of the story.
  * `codeless_term::input::quiesce()` and `discard()` exist for the
    exit path; the handoff calls `quiesce` before giving the terminal
    back, as `viewer::run` does before leaving, so a query reply on
    its way is not echoed by the shell-mode terminal.
  * The handoff slot: core's `commands/user.rs` inserts a `Handoff`
    state slot holding `Option<Box<dyn FnMut(&mut dyn FnMut() ->
    io::Result<ExitStatus>) -> io::Result<ExitStatus> + Send>>`; the
    viewer fills it through `Session::state_mut::<Handoff>()`
    (`crates/codeless/src/viewer.rs`, beside `redraw_on_resume`) with
    a closure that pauses input, quiesces, leaves, runs the program,
    enters, resumes input and sends the two redraw events. `serve` and
    `run` install nothing. The core never names a terminal crate
    (`crates/codeless-core/tests/dependencies.rs` enforces it).
  * The PTY harness: `codeless_ptytest::Harness`
    (`crates/codeless-ptytest/src/lib.rs`: `spawn`, `send_keys`,
    `modes`, `screen`, `wait_for`, `signal`) and
    `crates/codeless/tests/suspend.rs`, whose `ENTERED` and `RESTORED`
    mode sets are exactly what the fourth and fifth criteria check.
    `crates/codeless/tests/lifecycle.rs` shows a viewer started on a
    real file in the PTY.
  * `term.suspend`'s refusals (`crates/codeless/src/term_commands.rs`):
    `term.no_terminal` 1006 when no terminal is entered. A foreground
    command is not refused without a terminal: it inherits stdio.
* **What the story got wrong or left open.**
  * "Inherited stdio ... a fixture program that echoes what it reads
    from stdin proves this" assumed a process whose stdin *is* the
    terminal; under the viewer it is (codeless's stdin may be a pipe
    carrying the document, `codeless-term` reads `/dev/tty`, and the
    child should get the terminal, not that pipe: `stdin = "none"` and
    `"selection"`/`"document"` keep their meaning, and only when the
    declaration has no stdin wish does the child get `/dev/tty`
    opened for reading; question 7). The PTY test types into the
    child.
  * The story was silent on the input thread, on SIGINT, on the
    process group and on what holds the main loop. All four are above.
  * The hard rule "no command blocks the main loop for longer than a
    frame" and `foreground` meet; `term.suspend` already stops the
    whole process from inside a dispatch, so the precedent exists.
    The milestone asks Andreas to record the exception (question 7).
  * `foreground` with `stdout = "commands"` or `"status"`: the streams
    are the terminal's while the child runs, so there is nothing to
    capture; output-handling says a foreground command's stdout is
    treated as `ignore` and its exit status alone is reported.
* **Files touched:** `crates/codeless-platform/src/signals.rs`
  (ignore guard), `tty.rs` (`wait_readable`), `spawn.rs` (inherit,
  own-group choice, kill by pid), `crates/codeless-term/src/input/mod.rs`
  (pause and resume), `crates/codeless-core/src/commands/user.rs`
  (the `Handoff` slot, the `foreground` branch),
  `crates/codeless/src/viewer.rs` (installing the handoff), PTY tests
  in `crates/codeless/tests/`, `docs/configuration.md` (the mode
  table's `foreground` row). `runtime.rs` is not edited.
* **Split roles:** none by the guide's three triggers, but the story
  touches the terminal lifecycle, signals and threads, so the
  orchestrator runs `cargo xtask stress` on it before merging.
* **Points:** 6 (the input pause, the signal guard, the handoff slot
  and the PTY tests; the joint story's 5 covered filter too).
* **Model:** opus.

## Acceptance criteria

- [x] In the PTY harness, a `foreground` fixture program (a script that
      prints a prompt, reads one line from its stdin and prints it
      back) receives what the test types, and after it exits codeless
      has taken the terminal back: the modes are `ENTERED` again and
      the document is redrawn in full (the screen is the viewer's,
      with no trace of the program's output).
- [x] While the program runs, the terminal's modes are `RESTORED`
      (cooked, main screen, cursor shown, no bracketed paste, no mouse
      reporting), checked in the PTY harness between the program's
      prompt appearing and the typed line.
- [x] Keys typed while the program runs reach the program and never
      codeless: a key bound in codeless, typed to the program, has no
      effect after the return (the view is unchanged), checked in the
      PTY harness.
- [x] A `foreground` command that exceeds its configured timeout is
      killed, the invocation is 1005 (`user.timeout`), and the terminal
      is `ENTERED` again afterwards (no leftover cooked mode or main
      screen), in the PTY harness.
- [x] Ctrl-C typed while the program runs ends the program (or is
      handled by it) and codeless is still running afterwards, in the
      PTY harness.
- [x] Under `codeless run user.fg --wait` (no terminal entered) the
      program runs with codeless's own standard streams and the result
      reports its exit status; in a headless session the same, with no
      1006.
- [x] A `foreground` command declared `stdout = "commands"` runs no
      command from what it wrote to the terminal; its result has the
      exit status and empty streams (moved from output-handling, which
      proved it by unit tests only).

## Execution notes

* **Crates:** codeless-platform, codeless-term, codeless-core,
  codeless (the viewer).
* **Commands:** none new (extends the mode handling of `user.*`).
* **Depends on:** user-commands, filter-mode (the `wait_timeout`).
* **Model:** opus.

## As built (2026-10-29)

* **The handover** (`crates/codeless/src/viewer.rs::install_handover`):
  core ignores SIGINT and SIGQUIT (`signals::ignore_interrupts`, a
  guard that restores the old actions on drop) before the terminal is
  given away; then `input::quiesce()` (replies on their way are read
  and dropped while still raw, so before the pause), `input::pause()`,
  `lifecycle::leave()`; the program runs in codeless's own process
  group, with SIGINT and SIGQUIT back to the default in the child
  (`pre_exec`, as `system(3)` does) and stdin the terminal
  (`Input::Terminal`) when the declaration names none; then
  `lifecycle::enter()`, `input::resume()`, a resize and a resume event,
  and a full redraw. If `leave` fails, nothing runs.
* **Signatures.** `Handover = Box<dyn FnMut(&mut dyn FnMut()) ->
  io::Result<()> + Send>`; `Handoff::install(Option<Handover>)`; a
  handover that never calls the run is `user.handover_failed`. New
  platform API: `signals::ignore_interrupts`, `tty::wait_readable`,
  `spawn::Input::Terminal`, `RunSpec::own_group`, `Running::kill(grace)`.
  After hooks, `run_declaration`'s `Foreground` arm calls
  `foreground(registry, declaration, command)`.
* **The input thread** waits in `poll` slices of 50 ms and checks a
  pause flag between them, instead of blocking in `read`: twenty
  wake-ups a second while idle.
* **Results.** A foreground call returns a job that has already
  finished, result `{exit, stdout: "", stderr: "", truncated: false}`.
  A program that is missing is 1004 at once and the terminal is not
  touched. A timeout is SIGTERM to the pid, SIGKILL after 500 ms, then
  1005; never the group. A program a signal ends has `exit: null`.
  Without a handover (`codeless run`, `serve --headless`) the program
  has codeless's own streams; SIGINT and SIGQUIT are ignored there too.
* **Not covered:** Ctrl-Z while the program runs (out of the story's
  scope; the lifecycle's signal thread would stop the whole group).
  Windows: the guard is a stub that answers "unsupported", so a
  foreground command does not run there (best effort, D8). A foreground
  program that asks its own session over the socket waits for its
  timeout; `docs/configuration.md` says to use `async` for it.
* **Verified by the orchestrator:** red 4 of 4, fmt, clippy, deny; the
  suite green but the six file-watch targets (inotify held by another
  project's codegraph server). `cargo xtask stress` stops at the first
  failing target, a watch test, so the orchestrator ran its packages
  ten times by hand on CPU 0 with `--no-fail-fast`: nine runs clean but
  the watch targets, one with a tui file-finder test that fails on
  `main` too (backlog). On the evening of 2026-10-29, with the watches
  free, `cargo xtask stress` on `main` (bb30596): 10 of 10.
