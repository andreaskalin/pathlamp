# A panic in another thread leaves the terminal as the viewer set it

As a reader whose viewer survives a panic in a worker thread
I want the terminal to stay in the viewer's mode
so that the viewer keeps drawing and reading keys as before.

## Refinement

* **Found 2026-12-11** by panic-hook-socket: `codeless_term::lifecycle`
  installs a panic hook (`crates/codeless-term/src/lifecycle.rs`, after
  the signal handling) that restores the terminal (raw mode off, the
  alternate screen left) on a panic in **any** thread. A job's panic is
  caught and reported as `job.panicked`, a watcher's thread just ends,
  and the viewer runs on, but the terminal is now cooked: keys echo,
  the screen scrolls.
* **The fix,** as panic-hook-socket did for the socket file: restore
  only when the panic ends the viewer, that is on the thread that
  entered the terminal mode (its id recorded in `enter`, or where the
  hook is installed). Portable (`std::thread::current().id()`), no
  `cfg`.
* Touches the terminal lifecycle: **opus**; tests at the PTY level
  where possible. **Split roles:** none. **Points:** 2. **Model:** opus.

## Acceptance criteria

- [ ] A panic in a worker thread of a viewer in a PTY leaves the
      terminal in raw mode and the alternate screen: a key still moves
      the view and is not echoed (red before the fix).
- [ ] A panic on the main thread still restores the terminal, as today
      (the existing lifecycle tests).

## Execution notes

* **Files:** `crates/codeless-term/src/lifecycle.rs`; tests in
  `crates/codeless-term/tests/` or `crates/codeless/tests/` (PTY).
* **Depends on:** panic-hook-socket (its test approach).
