# Changes lost in an event overflow are found again

As a reviewer of agent-written code
I want the tree watcher to notice changes even when the system drops
its events
so that a large change (a branch switch, a formatter over the tree) is
not missing from the change feed.

## Refinement

* **Found 2026-12-05** in tree-watcher's "As built": when inotify's
  event queue overflows (`/proc/sys/fs/inotify/max_queued_events`,
  16384 by default), `notify` sets the rescan flag on an event, and the
  tree watcher ignores it. The changes lost are not reported until the
  file changes again.
* On a rescan flag, the watcher lists every watched directory again,
  as it lists one directory per window now, and reports what differs
  from what it knew (`created`, `modified`, `removed`), and watches
  any directory that appeared. The listing runs on the watcher's own
  thread, never the caller's.
* `modified` from a listing needs something to compare: the watcher
  keeps each known file's modification time and size, and reports a
  file whose either changed.
* **Split roles:** none. **Points:** 2. **Model:** opus (the watcher's
  thread and its window).

## Acceptance criteria

- [x] A test that injects an event with the rescan flag (the fake
      backend tree-watcher's unit tests use) after changing, creating
      and removing files without events gets one report per file, of
      the right kind.
- [x] A directory created during the lost events is watched after the
      rescan, and a later write in it is reported.

## Execution notes

* **Files:** `crates/codeless-fs/src/tree_watch.rs`, its tests.
* **Depends on:** tree-watcher. Before change-feed.

## As built (2026-12-06)

* `crates/codeless-fs/src/tree_watch.rs` only; `watch.rs` unchanged.
  The rescan flag reaches the thread through `forward(event, sender)`,
  which the `notify` callback calls: an event whose `need_rescan()` is
  true sends `Message::Rescan` (inotify's overflow event names no
  path, so before this it sent nothing). The window collects its
  messages in `Events` (the paths first named, and whether a rescan
  was asked); `run` takes any `Watch`, so a test drives the thread
  with the fake.
* `Tree::settle(touched, rescan, watcher)`: the touched paths first,
  as before, then with `rescan` `Tree::rescan` into the same `Window`,
  so a rescan's reports go out as one window's and a path is reported
  once. The rescan forgets watched directories that are gone, lists
  the others with `Listing::of`, removes known files their listing
  lacks (one still there but now left out by the rules is forgotten
  without a report, as in `settle`), creates files not known,
  modifies known files whose stamp changed, and watches and walks
  directories that appeared (`add`). It stops when the watcher drops.
* `known` is now a map from each file to its `Stamp` (modification
  time and size, either `None` when unreadable), taken from the walk's
  entries in `scan` and `Listing::of`, and updated by `settle`.
* Tests (unit, in the module): the flag maps to `Rescan`; a rescan
  after unreported changes, creations and removals in the root and a
  subdirectory reports each once, of the right kind, and nothing on a
  second rescan (AC1); a directory made during the lost events is
  watched (the `Recording` fake keeps its watches), its files created,
  and a later write in it is created (AC2); a file whose size or mtime
  (`File::set_modified`) changed is modified and an unchanged one is
  not; a rescan ends when the watcher drops; and `run` itself turns a
  `Rescan` message into a report. All by construction, no wall clock
  but the thread test's failsafe timeout.
