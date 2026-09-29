# Entering and leaving the terminal

As a reader
I want codeless to take over the terminal on start and always give it
back correctly, however it exits
so that my shell is never left broken after I close a file.

## Refinement

* `codeless-term` owns one `enter()` and one `leave()`: raw mode on,
  alternate screen, cursor hidden, bracketed paste on; the exact
  inverse on leave, ending with raw mode off and the cursor shown.
  Nothing else in the codebase calls a raw-mode or alternate-screen
  function directly (hard rule: only `codeless-term` writes escape
  sequences).
* One restore routine. Normal quit, the panic hook, `SIGTERM` and
  `SIGHUP` all call the same `leave()` before the process ends; the
  suspend story (below) reuses it too. There is exactly one code path
  that resets terminal modes, not one per exit reason.
* The panic hook is installed once, in `enter()`, and chained: it
  calls `leave()`, then the previous hook (so panic messages and
  backtraces still print), then lets the process abort or unwind as
  Rust normally would.
* `SIGTERM` and `SIGHUP` are handled with `signal-hook`
  (`codeless-platform`'s `signals` module), restoring the terminal before the process
  exits with the conventional 128+signal status.
* A terminal left in raw mode is the worst bug a terminal program can
  have: this story's tests exist specifically to make that
  unrepresentable, not just unlikely.
* Out of scope: suspend/resume (its own story, reusing `leave()` and
  a matching `resume()`), and refusing to suspend without job control
  (also the suspend story).

## Acceptance criteria

- [ ] Harness test: after a normal `q` exit, the child's terminal
      modes (as read back from the PTY) show raw mode off and the
      cursor visible.
- [ ] Harness test: after `kill -TERM`, the same checks pass.
- [ ] Harness test: after `kill -HUP`, the same checks pass.
- [ ] Harness test: after `codeless --debug-panic` (a debug-only flag
      that forces a panic), the same checks pass and the panic
      message still reaches stderr.
- [ ] `enter()` followed immediately by `leave()`, called twice in a
      row, produces the same terminal state as once (idempotent
      leave).

## Execution notes

* **Crates:** codeless-term, codeless-platform (signals, tty),
  codeless (panic hook installation, `--debug-panic` flag).
* **Commands:** none.
* **Depends on:** pty-harness.
* **Model:** opus.
