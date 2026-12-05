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

- [ ] A test that injects an event with the rescan flag (the fake
      backend tree-watcher's unit tests use) after changing, creating
      and removing files without events gets one report per file, of
      the right kind.
- [ ] A directory created during the lost events is watched after the
      rescan, and a later write in it is reported.

## Execution notes

* **Files:** `crates/codeless-fs/src/tree_watch.rs`, its tests.
* **Depends on:** tree-watcher. Before change-feed.
