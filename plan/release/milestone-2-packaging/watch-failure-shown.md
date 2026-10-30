# Say when a file cannot be watched

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **From the backlog** (moved 2026-10-30: bugs are fixed before the
  release, Andreas). As it was written there:

**Say when a file cannot be watched.** On 2026-10-28 a viewer
started while the system's inotify watches were used up (another
program held 440 000 of 524 288) and never reloaded its file
(Andreas). `Watch::sync` (`crates/codeless-core/src/watch.rs`)
drops the error of `Watcher::watch` silently; it tries again after
each dispatch, so a key press after the watches are free starts the
watch, but nothing tells the reader. Wanted: a status message (or a
mark in the status line) while a shown file is not watched, naming
the reason (`inotify watch limit reached`), and the same in
`doc.info`. A failed `Watcher::new` (instance limit) gives up the
poster for good today: it should be retried too. Small; a bug fix
in nav or core.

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

* **Crates:** codeless-core (`watch.rs`), nav.
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.
