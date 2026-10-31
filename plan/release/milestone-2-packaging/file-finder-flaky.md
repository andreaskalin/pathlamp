# The flaky file-finder test

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **From the backlog** (moved 2026-10-30: bugs are fixed before the
  release, Andreas). As it was written there:

**A flaky file-finder test.** `a_refused_accept_keeps_its_message_while_the_walk_makes_no_progress`
(`crates/codeless-tui/tests/file_finder.rs`) failed 7 of 10 runs on
`main` pinned to one CPU (2026-10-29; once in ten whole-suite stress
runs). Either the test's "quiet turn" misses an event the walk
publishes between `screen` and its check, or the message is lost
when the walk finishes: find out which, then fix the test or the
code. A bug story.

* Test first: a `red:` commit that shows the bug (or, for a flaky
  test, the failure made reliable or its rate before and after),
  then the fix. If the cause turns out to be other than described,
  say so in "As built".
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless-tui (tests), codeless-core if the code is wrong.
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.

## As built

* Cause (a), a test bug; the code is right. The walk's progress is
  published, and taken by the finder, inside the turn that dispatches
  a command, so the finder may already have replaced "no file
  matches" with "walking: N files" during the refused accept. The
  quiet turn then drained that event and saw no new one, so it called
  the turn quiet while the walk's words were on the screen. The
  message is not lost when the walk ends (`tell(None)` clears only
  "walking: " messages).
* The 7-of-10 rate of 2026-10-29 did not reproduce (0 of 130 pinned
  runs). The red test forces the ordering instead: 20 viewers on one
  5000-file project, each repeating the refused accept until the
  walk reports inside it; 20 of 20 failed before the fix.
* Fix: `quiet_turn` drops queued events, says the refusal again, then
  renders and looks for new events; only an event the test itself
  sees can then change the screen. Test-only (`file_finder.rs`).
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1,
  the `file_finder` test binary 50 of 50 pinned to CPU 0.
