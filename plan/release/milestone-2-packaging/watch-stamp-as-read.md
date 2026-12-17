# The watch compares with the file as it was read

As a reader following an agent's changes on macOS
I want a change made while a file opens to be shown
so that the view never stays on an older version than the file.

## Refinement

* **Found 2026-12-17** by the day's review of watch-setup-events-macos.
  `Watcher::watch` (`crates/pathlamp-fs/src/watch.rs`, about line 192)
  stamps the file when the watch starts, but the core read the file
  earlier: the open command reads it (`commands/doc.rs`, about line
  1403) and `Watch::sync` (`crates/pathlamp-core/src/watch.rs`, about
  line 168) watches after the command. On macOS: open reads v1, an
  agent writes v2, `watch` stamps v2, FSEvents delivers v2's event
  late, its stamp matches, it is dropped: the view shows v1 until the
  next change. (On Linux that write was lost before too, since
  inotify starts after it: the same fix closes it there, if the first
  event or a check at watch time compares with what was read.)
* **Fix:** the stamp compared is the one of the content read: the
  reader records it with the document and passes it to the watch;
  `watch` with no stamp keeps today's behaviour. If at watch time the
  file's stamp already differs from the one read, that is a change
  and is reported (on every platform).
* **Also (same code, review finding 3):** the watcher thread holds
  the `known` lock while it reads the file's metadata, for every
  event: on a hung network mount `watch`/`unwatch` on the main loop
  would wait. Read the metadata only while a record exists, and
  outside the lock.

## Acceptance criteria

- [x] A test: the file changes between the read and the watch; the
      change is reported (red first, on Linux).
- [x] A unit test that the metadata is read only for a path with a
      record, and no lock is held while it is read (or the code makes
      that evident; say how in the as-built notes).

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-17)

* **pathlamp-fs** (`crates/pathlamp-fs/src/watch.rs`): `watch` and
  `watch_as_read` share `watch_since`. For `Some(read)` the directory
  watch is registered first, then the file's current stamp is compared
  with `read`. If they differ (a vanished file included) no record is
  kept, so the first event cannot be dropped as stale, the path is put
  in the watched set and sent on the thread's own channel
  (`self.stop`, a `Sender<Option<PathBuf>>`), and the thread reports it
  as any event. If they match, `read` is the record of the first event
  (on macOS a late event for a write before the read is dropped; one
  for a later write is not). `watch` records the stamp taken at watch
  time, as before.
* **Metadata outside the locks.** `first_event_is_stale_with` removes
  the record in a `let` statement, whose temporary guard is dropped at
  its end, and only then calls `read`, and only if a record existed.
  In the thread, `take` reads membership of `known` into a `let` (the
  guard is gone at the semicolon) before the stale check. The test
  `the_metadata_is_read_with_the_record_lock_free` holds the first;
  the second is evident from the code. `first_event_is_stale` (taking
  an eager stamp) remains only for the writer's unit tests, as
  `#[cfg(test)]`.
* **pathlamp-core.** `doc.rs`: `parse_stamped` takes `stamp_of` of the
  file just before `parse` reads it (none for standard input); `doc.open`
  (through `load_stamped`; an already open document or a stream gives
  none) and `doc.reload` hand it to `Watch::note_read`, which keeps one
  stamp per open path and only while a poster is set. `Watch::sync`
  passes it to `FileWatcher::watch_as_read` (`None` when unknown) and
  forgets stamps of files no longer open. No change to the document
  model or any documented contract. `FileWatcher for Watcher` forwards
  `watch_as_read`.
* **Reload.** The watch of a file is not restarted by a reload (it is
  already live), so a write after a reload's read is an event on the
  live watch and has no record to be dropped by. The reload still notes
  the new stamp, for a watch that failed and is tried again by a later
  `sync`.
* No test of its own was added: the writer's five cover the behaviour.
* Orchestrator, 2026-12-17: `xtask red` showed d7278795 red (five
  tests); `ci --affected` passed. Merged. The split of one FSEvents
  record into several notify events, which defeats the first-event
  rule, is its own story (watch-event-burst).
