# The first file's hook has the socket

As a reader with a `doc.opened` hook
I want the hook run for the file named on the command line to get
`CODELESS_SOCKET` and `CODELESS_SESSION`, as every later run does
so that a hook can call back into the viewer that ran it from the
first file on.

## Refinement

* **Found** trying ext 1's demo (2026-10-29; moved from the backlog).
  `viewer::run` (`crates/codeless/src/viewer.rs`) opens the file
  (`event_loop.open`, and `open_first_of` for several files) before
  `bind`, and `bind` is what calls `Session::set_socket`. The hooks of
  the first `doc.opened` run in `Session::dispatch` straight after the
  open, so that one run has no socket in its environment. `serve`
  (`crates/codeless/src/serve.rs`) sets the socket before any command
  and is not affected.
* **The fix: bind first, or hold the hooks.** Either bind the socket
  before the first open, or keep the first open's hook runs until
  `set_socket`. The implementer picks one and records why in "As
  built". Whatever it is must keep:
  * a file that cannot be opened exits 1 with the error on stderr, and
    leaves no socket file behind;
  * `-F` with a pipe that fits the screen (`print_pipe_if_it_fits`)
    prints and exits, and leaves no socket file behind;
  * a session name already running, or an invalid one, still exits 1
    with its message. Which of "cannot open" and "already running" is
    reported first when both hold is not promised: say which in "As
    built";
  * `--no-socket` and a failed bind: the hook runs, without the two
    variables, as today.
* Prefer a change in `crates/codeless/src/viewer.rs`. If the fix needs
  `codeless-core`'s hooks code (`commands/hooks.rs`), stop and report:
  another story is adding tests there.
* **Split roles:** none (start-up order, not the main loop's turn).
  The orchestrator runs `cargo xtask stress` before merging.
* **Points:** 2. **Model:** opus (socket and start-up order).

## Acceptance criteria

- [ ] A viewer started on a file with a `doc.opened` hook (a script
      that writes its environment to a file) gives that first run
      `CODELESS_SOCKET` and `CODELESS_SESSION`, equal to what
      `session.info` reports; black box, through the real binary in
      the PTY harness or as the existing hooks tests start it.
- [ ] The same with several files on the command line.
- [ ] A file that cannot be opened, and `-F` on a pipe that fits,
      leave no socket file in the runtime directory; `--no-socket`
      still runs the hook, without the variables.

## Execution notes

* **Crates:** codeless (the binary).
* **Commands:** none.
* **Depends on:** hooks, context-passing.
* **Model:** opus.
