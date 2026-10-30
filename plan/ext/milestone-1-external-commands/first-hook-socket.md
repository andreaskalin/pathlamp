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

## As built

* **Bind first.** `viewer::run` binds the socket, and so calls
  `Session::set_socket`, before `open_first_of` and `event_loop.open`.
  Holding the hook runs would have needed `codeless-core`'s hooks code,
  which another story is changing; binding first is a change of order
  in `crates/codeless/src/viewer.rs` alone. A failed bind or
  `--no-socket` never calls `set_socket`, so those hooks run without
  the two variables, as before.
* **Early exits.** The opening, `place` and `-F` steps moved into one
  helper, `viewer::open`, which returns the exit status when the
  viewer is not to run. On that path the event loop is dropped first,
  so a request that came in meanwhile has its reply channel closed
  rather than holding up the server's shutdown, then the server, whose
  drop stops accepting and removes the socket file. A file that cannot
  be opened (exit 1, error on stderr), a pattern that does not compile
  (exit 2) and `-F` on a pipe that fits (exit 0) leave no socket file.
* **Error order.** When the session name is already running (or is
  invalid) and the file cannot be opened, the session error is
  reported (`codeless: … already running`, exit 1) and the file is not
  opened. Before this story it was the other way round.
* **Side effects:** while `-F` waits for a pipe to end or fill a
  screen, the socket now exists; a request sent then waits for the
  loop, or gets end of file if the pipe fits and the viewer exits. The
  status-line message of a failed bind is set after the open, so
  opening the document does not clear it.
* **Tests:** `crates/codeless/tests/viewer_hooks.rs`, the real binary
  in the PTY harness with a `doc.opened` hook that appends
  `CODELESS_FILE`, `CODELESS_SOCKET` and `CODELESS_SESSION` to a file:
  one file and several files (compared with `session.info` over the
  socket), a missing file, `-F` on a pipe that fits, `--no-socket`.
* **Backlog:** nothing new.

## Execution notes

* **Crates:** codeless (the binary).
* **Commands:** none.
* **Depends on:** hooks, context-passing.
* **Model:** opus.
