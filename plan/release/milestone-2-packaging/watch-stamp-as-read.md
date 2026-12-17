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

- [ ] A test: the file changes between the read and the watch; the
      change is reported (red first, on Linux).
- [ ] A unit test that the metadata is read only for a path with a
      record, and no lock is held while it is read (or the code makes
      that evident; say how in the as-built notes).

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), sonnet (implementer).
