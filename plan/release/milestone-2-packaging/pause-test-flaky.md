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

- [ ] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless-term (`input/mod.rs`).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.
