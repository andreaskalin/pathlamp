# On macOS a directory the watcher cannot read is reported

As a reader following an agent's changes on macOS
I want `user.changes` to say which directory it could not watch
so that a silent gap in what it follows never looks like "no changes".

## Refinement

* **Found 2026-12-16** by GitHub run 49739070710 (job `macos`, after
  changes-on-macos moved the watcher to FSEvents, P101):
  `crates/pathlamp-core/tests/changes_edges.rs`
  `the_system_watcher_says_which_directory_it_could_not_watch_and_a_whole_tree_says_nothing`
  (line 196) and `crates/pathlamp-fs/tests/tree_watch_unwatched.rs`
  `a_directory_that_cannot_be_watched_is_the_reason_unwatched_gives`
  (line 47) get no `unwatched` reason for a directory of mode 000.
* **Why:** `crates/pathlamp-fs/src/tree_watch.rs` learns a reason only
  from `watcher.watch(dir)` failing (`cannot_watch`). inotify fails on
  an unreadable directory; FSEvents does not. The walk's own error for
  that directory (`let Ok(entry) = entry else { continue }`) is
  dropped.
* **Fix:** a walk error that names a directory it could not read is a
  reason too (`cannot_watch` with that path and error), on every
  platform; the first reason is kept as today.

## Acceptance criteria

- [x] On Linux a unit test with a fake watcher that never fails shows
      an unreadable directory gives the `unwatched` reason (red first).
- [x] The two tests above pass in the `macos` job.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-16)

* `Tree::scan` passes walk errors to `unreadable_directory`: an
  `ignore` error with a path that is a directory and `PermissionDenied`
  becomes the `unwatched` reason; a vanished file, a broken link, a
  loop and pathless errors do not.
* Merged 2026-12-16 after `ci --affected`; ticked once the `macos` job
  passes the two tests.

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the macos job. Ticked.
