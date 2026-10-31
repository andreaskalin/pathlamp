# The flaky alternate-screen tests

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **From the backlog** (moved 2026-10-30: bugs are fixed before the
  release, Andreas). As it was written there:

**A flaky alternate-screen test file.** On 2026-10-30 all five
viewer tests of `crates/codeless/tests/alternate_screen.rs` timed out
in one `cargo xtask ci` run on first-hook-socket's branch, the screen
showing `rows.txt` open and empty; three reruns passed. Every test
writes the same `CARGO_TARGET_TMPDIR/alternate-screen/rows.txt`
(`document()`), so one test's `fs::write` can truncate the file
another is opening. A file per test fixes it. A bug story, small.

* Test first: a `red:` commit that shows the bug (or, for a flaky
  test, the failure made reliable or its rate before and after),
  then the fix. If the cause turns out to be other than described,
  say so in "As built".
* **Split roles:** none. **Points:** 1. **Model:** haiku.

## Acceptance criteria

- [x] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless (tests).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** haiku.

## As built

* Cause as described: every viewer test wrote the same
  `alternate-screen/rows.txt`. `document(name)` now writes
  `alternate-screen/<name>.txt`, one name per test.
* The red commit's test asserts two tests get different paths; it
  shows the shared file, not the timing failure itself.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1,
  the `alternate_screen` test binary 50 of 50 pinned to CPU 0.
