# The viewer's panic tests do not race each other

As a maintainer
I want `viewer::tests::a_panic_on_the_main_thread_removes_the_socket_file`
to pass every time
so that the full suite is not red by chance.

## Refinement

* **Found twice:** 2026-12-14 (an agent's `cargo xtask ci` beside
  another, release 2 notes, "Known, not yet a story") and 2026-12-15
  (the orchestrator's check of ci-affected: "the socket file is still
  there", `crates/pathlamp/src/viewer.rs:526`).
* **Reproduced without load:** `cargo test -p pathlamp --bin pathlamp
  viewer::tests` failed 1 run in 3 (2026-12-15). The two tests,
  `a_panic_in_another_thread_leaves_the_socket_file` and
  `a_panic_on_the_main_thread_removes_the_socket_file`, run in parallel
  and both register the real cleanup (`guard_removal`), which works
  through the process-wide panic hook; the comment above them says
  every registered cleanup runs on every panic.
* Find whether only the tests race (then fix the tests, for example by
  serialising them or by keying the cleanup so that one test's
  registration cannot hide the other's) or the cleanup itself can miss
  its own thread's panic when a second registration comes at the same
  moment (a product bug: stop and report before fixing).

## Cause (found 2026-12-15, a product bug)

* `on_panic_hook` (`crates/pathlamp-term/src/lifecycle.rs`, about line
  311) takes `ON_PANIC` with `try_lock`; on `WouldBlock` it runs **no**
  cleanup, its own included. The lock is held by another thread's panic
  hook while it runs the cleanups, and by `lifecycle::on_panic` while it
  registers one. So a panic on the main thread at the same moment as a
  job's or watcher's panic leaves the socket file (and whatever else the
  cleanups restore) behind. In the tests, the other test's worker panic
  or registration holds the lock.
* Evidence: a probe in the `WouldBlock` branch matched each of 4
  failures in 1 000 runs of `viewer::tests`, on the failing test's
  thread; a test that holds the lock in another thread's hook (a second
  cleanup that blocks while a thread named `probe-holder` panics) fails
  50 of 50.
* **Fix (orchestrator, 2026-12-15):** a panicking thread always runs
  the cleanups: hold `ON_PANIC` only to copy the cleanups out (shared,
  e.g. `Arc`), take it blocking, and run them with the lock released;
  a thread-local flag keeps a panic inside a cleanup on the same thread
  from re-entering. Serialising the tests would hide the bug.
* **Split roles** (panic cleanup, the terminal's restore): one agent
  writes the red test (the 50-of-50 one, in `pathlamp-term`'s lifecycle
  tests or beside the viewer's), the orchestrator checks it red, a
  second implements.

## Acceptance criteria

- [ ] The cause is named in "As built" (above: "Cause").
- [ ] A panicking thread runs the registered cleanups also while another
      thread's hook or a registration holds the lock: a test makes that
      timing certain and fails before the fix.
- [ ] `cargo test -p pathlamp --bin pathlamp viewer::tests` passes 200
      runs in a row (a loop), and the full suite passes.

## Execution notes

* **Crates:** pathlamp.
* **Points:** 3 (2 before the cause was found).
* **Model:** opus (the panic hook and the terminal's cleanup).
