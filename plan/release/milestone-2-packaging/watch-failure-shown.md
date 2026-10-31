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

- [x] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless-core (`watch.rs`), nav.
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.

## As built

* Cause as described: `Watch::sync` dropped the errors of
  `Watcher::watch` and `Watcher::new`, and took the poster, so a
  failed start was never tried again.
* `crates/codeless-core/src/watch.rs`: a `FileWatcher` trait and a
  `WatcherFactory` (the system's watcher by default; the seam the
  tests use to fail); `Watch` keeps the poster, retries a failed start
  and failed watches after every command, and keeps the reason per
  open file, dropped when watching succeeds or the file closes.
  `Session::set_watcher_factory` and `Session::watch_failure`.
* `crates/codeless-fs/src/watch.rs`: notify's `MaxFilesWatch` becomes
  `inotify watch limit reached`; other errors keep their text.
* `doc.info` gains `unwatched?` (contract row edited by the
  orchestrator); the viewer (`reload::unwatched`) says `not watched:
  <reason>` once per file and reason; like any message, the next key
  clears it. A permanent mark in the status line was not built:
  `doc.info` holds the reason for as long as it lasts.
* Tests: `crates/codeless-core/tests/watch_failure.rs` (5),
  `crates/codeless-tui/tests/watch_failure_status.rs` (3), two unit
  tests in codeless-fs.
* Verified by the orchestrator: `cargo xtask ci` green, red 3 of 3,
  `cargo xtask stress` 10 of 10 (on main with view-info-cursor and
  file-finder-flaky; before those, 2 of 10 on their tests).
