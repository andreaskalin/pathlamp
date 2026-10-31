# The flaky pause test

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **Found 2026-10-31** by file-finder-flaky's agent: during a
  `cargo xtask red` run on a loaded machine (other agents building),
  `input::tests::pause_waits_for_a_running_reader_to_acknowledge_and_not_for_one_that_is_not_running`
  (`crates/codeless-term/src/input/mod.rs`) failed; the full suite
  passed right after.
* A likely cause, not yet shown: the pause state's `reading` is one
  flag for the process, not a count of readers. A reader thread left
  over from an earlier test (`while_paused_…` drops its pipe at the
  end, and its thread ends a moment later) can set `reading = false`
  after this test's `start_reading` set it, so `pause()` returns
  before this test's reader has paused. In the viewer only one reader
  runs, so it may be the tests' isolation rather than the code; find
  out, and fix the test or the code.
* Test first: a `red:` commit that shows the bug (or, for a flaky
  test, the failure made reliable or its rate before and after),
  then the fix. If the cause turns out to be other than described,
  say so in "As built".
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [x] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless-term (`input/mod.rs`).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.

## As built

* The code was wrong, not only the test: `Pause.reading` in
  `crates/codeless-term/src/input/mod.rs` was one flag for the
  process, and every device thread set it false when it ended, so a
  reader that ended while another ran made `pause()` return before the
  running one had paused. It is now a count, `readers`: `start_reading`
  adds one, a thread that ends (or fails to start) takes one away, and
  `pause()` waits while `readers > 0 && !paused`.
* The failure did not reproduce unloaded (50 of 50 before the fix).
  The red test makes it certain: reader A, then B, A ends and is gone,
  then `pause()` must still find B paused.
* Limit kept: `paused` is still one flag, so with two readers running
  at once `pause()` returns when either has paused. The viewer runs
  one reader.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1,
  `cargo xtask stress` 10 of 10, the codeless-term lib tests 50 of 50
  pinned to CPU 0.
