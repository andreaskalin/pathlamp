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

- [x] A panic in a worker thread of a viewer in a PTY leaves the
      terminal in raw mode and the alternate screen: a key still moves
      the view and is not echoed (red before the fix).
- [x] A panic on the main thread still restores the terminal, as today
      (the existing lifecycle tests).

## Execution notes

* **Files:** `crates/codeless-term/src/lifecycle.rs`; tests in
  `crates/codeless-term/tests/` or `crates/codeless/tests/` (PTY).
* **Depends on:** panic-hook-socket (its test approach).

## As built

* **The fix:** `codeless_term::lifecycle` records the id of the thread
  that first calls `enter` (where the panic hook is installed, as
  panic-hook-socket's `guard_removal` does), and the hook restores the
  terminal only when the panicking thread is that one
  (`restore_on_panic` in `crates/codeless-term/src/lifecycle.rs`).
  Recorded once, not on every `enter`, so a re-`enter` (the handover
  after a `foreground` program) can never move it to another thread.
  `std::thread::current().id()`: no `cfg`.
* **Tests:** PTY tests in `crates/codeless-term/tests/lifecycle.rs`,
  through the `codeless-term-fixture` binary (codeless-term's own test
  fixture, not the shipped viewer; no test-only command was added to
  `codeless`). Two new fixture steps: `worker-panic` panics in a spawned
  thread and joins it, `panic` panics on the main thread.
  * Criterion 1: `a_panic_in_another_thread_leaves_the_terminal_entered`
    (`enter`, `worker-panic`): the fixture exits normally and the pty is
    still raw (the line discipline has echo and canonical mode off, so a
    key is not echoed), on the alternate screen, cursor hidden,
    bracketed paste on. Red before the fix (all modes restored).
    Checked at the line-discipline level rather than by a key moving a
    viewer's view: making a worker of the real binary panic would need
    a shipped test-only command.
  * Criterion 2: `a_panic_on_the_thread_that_entered_restores_every_mode`
    (the modes are restored and the panic message reaches the main
    screen) and
    `a_main_thread_panic_after_a_worker_panic_still_restores_every_mode`.
    Both passed before the fix too, as they should; there was no
    main-thread panic test in the lifecycle tests before.
