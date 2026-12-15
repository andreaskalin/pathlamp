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

## Acceptance criteria

- [ ] The cause is named in "As built".
- [ ] `cargo test -p pathlamp --bin pathlamp viewer::tests` passes 200
      runs in a row (a loop), and the full suite passes.

## Execution notes

* **Crates:** pathlamp.
* **Points:** 2.
* **Model:** opus (the panic hook and the terminal's cleanup).
