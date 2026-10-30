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

- [ ] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless-tui (tests), codeless-core if the code is wrong.
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.
