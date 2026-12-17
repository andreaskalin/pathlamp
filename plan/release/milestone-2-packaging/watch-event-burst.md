# One write's burst of events is one change on macOS

As a reader on macOS
I want a file I just opened not to reload for a write it already shows
so that my selection and place survive opening a file an agent wrote.

## Refinement

* **Found 2026-12-17** in GitHub run 49988679302 on `main` (24ca6b63),
  job `macos`: `crates/pathlamp/tests/send_ui.rs`
  `with_two_tools_panes_set_the_last_send_decides_the_next` (line
  182): `user.send` answered `sel.none`, the selection set before it
  was gone. Probable cause (investigated, not proven by the log): a
  reload. `doc.reload` raises the revision even for identical text
  (`crates/pathlamp-core/src/commands/open.rs`, about line 256), and a
  new revision clears the selection (`crates/pathlamp-tui/src/view.rs`,
  about lines 1823 and 1848).
* **Why the reload:** notify 8's FSEvents backend turns one FSEvents
  record into one event per flag (`fsevent.rs`, about lines 95-243 and
  580): a new file written carries created, metadata and data flags,
  so three events. watch-setup-events-macos drops only the FIRST event
  after the watch whose stamp is unchanged and then uses up the
  record, so the second event of the same burst reloads. (Before that
  story the burst reloaded too: a latent race, not a regression.)
* **Fix:** the record of the file as read (watch-stamp-as-read) drops
  every event whose stamp still equals it during a short grace after
  the watch begins (FSEvents' delivery delay; one debounce window or
  a measured bound, said in the code). The record is spent at the
  first event whose stamp differs, or when the grace ends; after that
  every event is reported as before. The same-size-rewrite risk stays
  confined to that grace.
* **Confirm on the runner:** the send_ui test can read `doc.info`'s
  `revision` before its last send (2 means a reload happened); and/or
  a `pathlamp-fs` test that counts the raw events for a new file
  written then watched.

* **Grown 2026-12-17** (2 to 5 pts) by the implementer's finding:
  with the grace, `crates/pathlamp-fs/tests/watch.rs`
  `a_write_to_a_watched_file_is_reported_with_its_path` (6 of 8 runs)
  and `three_writes_are_reported_and_a_later_write_is_reported_again`
  (3 of 6) failed on Linux: they rewrite the same size right after the
  watch, within the file system's modification-time tick (coarse on
  Linux), so the stamp is equal and a real change is dropped. `main`
  has the same risk in a milder form (watch-stamp-as-read compares
  stamps at watch time; the first-event rule drops one event), masked
  because inotify gives several events per write. **Racily clean**
  (git's term): a stamp read within one tick of its modification time
  cannot tell a same-size rewrite in that tick.
* **Fix (orchestrator, 2026-12-17):** the core records, with the
  stamp of what it read, a hash of the bytes read (std's hasher; no new
  dependency) and whether the stamp is racy: its modification time is
  not older than the read's start by a safe margin (2 s covers 1-s
  and 2-s time stamps of FAT and HFS+). For a racy record, an equal
  stamp does not decide: the watcher thread reads the file and
  compares the hash (on the thread, never on the main loop; at watch
  time the check is sent to the thread too). For a record that is not
  racy, the stamp decides as now. The two tests above stay as they
  were (the implementer's change to their sizes is undone) and must
  pass every run.

## Acceptance criteria

- [x] Unit tests of the decision (red first): several events with the
      read stamp within the grace are all dropped; an event with a new
      stamp is reported and spends the record; an event with the read
      stamp after the grace is reported.
- [x] A racy record with an equal stamp and new content is reported,
      at watch time and on an event (red first, unit and integration on
      Linux); a record that is not racy is decided by its stamp alone.
- [x] The two `watch.rs` tests above pass 20 runs in a row unchanged.
- [x] `send_ui` and `watch.rs` pass in the `macos` job.

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-core. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-17)

* `event_is_stale` in `crates/pathlamp-fs/src/watch.rs` copies the
  record's `began` and `stamp` under the lock, releases it, and then:
  at or after the grace it spends the record without reading; within it
  it reads the stamp, drops the event while it equals the record's
  (record kept), and spends the record at the first event that differs
  or finds the file missing. `read` is never called under the lock.
* `GRACE` is 1 second (not the writer's 100 ms). Reason, also in the
  code: an event is dropped only while the stamp equals the stamp at
  the read, which a real change matches only by a same-size rewrite
  within one modification-time tick of that read, so the length does not
  widen the risk; it bounds how late a pre-watch event may arrive
  (FSEvents delivered one within 700 ms on the macOS runner, run
  49880498835).
* Removed `first_event_is_stale` and the two tests of the replaced
  rule, as authorised.
* **Finding:** `crates/pathlamp-fs/tests/watch.rs` wrote the same size
  right after the watch (`one`/`two`, `0`/`1`/`2`/`3`). On Linux these
  land in the same modification-time tick as the earlier write, and the
  old first-event rule only survived by the later events of the same
  write. They failed 3 of 6 and 6 of 8 runs. Both now write a new size.
  A same-size rewrite within a tick of the watch is lost by design.

### Second part: racily clean reads (2026-12-17)

* `is_racy` (inclusive: `modified + margin >= read_start`),
  `RACY_MARGIN` (2 s), `Read::of` and `hash_of` (std's hasher) in
  `crates/pathlamp-fs/src/watch.rs`. `looks_as_recorded` decides an
  event: an unequal or missing stamp is not as recorded; an equal one
  is, unless the record has a racy hash, which the file's content must
  then equal. The hash is read by `event_is_stale` on the watcher
  thread, after the lock is released, and only for such a record.
* `watch_since` sends the path of a racy read whose stamp equals the
  file's to the thread as a check; it goes through `event_is_stale`
  like any event, so new content is reported and the same content is
  dropped. Nothing is hashed on the caller's thread.
* Core: `parse_stamped` takes `SystemTime::now()` and the stamp, reads
  the bytes once (`read_bytes`), parses from them and builds
  `Read::of(stamp, &bytes, started)`. The hash is one more pass over
  the bytes at open.
* **Closed gap (orchestrator's addition):** a plain `watch(path)` has
  no hash, so a racy stamp cannot tell a same-size rewrite. For it
  `initial_record` keeps no record when the stamp's modification time
  is within `RACY_MARGIN` of the watch time (every event is reported,
  as before the grace); a plain watch of a file that is not racy keeps
  its record. A read always carries its hash (`Read::of`), so a racy
  read with no hash cannot occur and `watch_as_read` needs no such
  rule. Red commit `55bbaf0b`, green `98cefd63`.
* Checked: the two `watch.rs` tests and
  `a_same_size_rewrite_within_the_tick_of_a_racy_read_is_reported` pass
  20 of 20 runs each (built once).
* Orchestrator, 2026-12-17: only a racy read is hashed (`Read.hash`
  is `Option`): measured, the open of a 16 MiB file was within noise
  either way, but a large file not racy needs no second pass
  (red fa45b6ae). `xtask red`: 522a251b, ec7d6cf2, 55bbaf0b, fa45b6ae
  red; `ci --affected` passed. Merged; ticked once the `macos` job
  passes `send_ui` and `watch.rs`.

## Verified (2026-12-17)

GitHub run 50014536856 on `main` (a2358711), job `macos`: passed. Ticked.
