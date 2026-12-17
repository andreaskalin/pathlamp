# Every open records what it read, and a spent record is the right one

As a reader following an agent's changes
I want every way of opening a file to watch it as it was read
so that no change is hidden and no reload is spurious.

## Refinement

* **Found 2026-12-17** by the day's second review (merges after
  24ca6b63):
  1. `load()` (`crates/pathlamp-core/src/commands/doc.rs`, about line
     768) drops the `Read`; only `doc.open` and `doc.reload` call
     `note_read`. Opens through `load()` (`nav.rs` about lines 173, 303,
     630, 662; `mark.rs` 74, 156; `sym.rs` 1041: following a link,
     marks, symbols, going to a file) get a plain watch. A write that
     keeps an old mtime (`cp -p`, `rsync -t`, `touch -r`) and changes the
     size, landing between the read and the watch, is then in the stamp
     taken at watch time, and its events within the grace are dropped:
     the view stays old.
  2. `event_is_stale` (`crates/pathlamp-fs/src/watch.rs`, about lines
     423-442) removes a spent record by path after releasing the lock:
     an `unwatch` and a new `watch_as_read` of the same path in between
     lose the new record (one spurious reload). Remove only while the
     record is the one read (its `began`).
  3. `parse_stamped` (`doc.rs`, about lines 1497-1505) hashes every racy
     read, though `note_read` drops it without a poster (`render`,
     `run`, sessions that watch nothing): a large just-written file
     costs a pass on the main loop for nothing. Hash only when the
     read will be watched.

## Acceptance criteria

- [x] Each open path records its read (a test per path family: link,
      mark, symbol, go-to-file), red first.
- [x] A test that a spent record removed late keeps a newer record of
      the same path, red first.
- [x] A test that a read nobody watches is not hashed, red first.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-17)

* **Every open records its read.** `load_noted` (`commands/doc.rs`) is
  `load` for a document about to be opened: it keeps the `Read` in `Open`
  (`keep_read`). The callers that open (`nav.goto`, `nav.jump`, `nav.back`
  and `nav.forward`, `readable_file` for `nav.follow`, `dir.enter`,
  bookmarks and sibling steps, `mark.jump`, `sym.definition`) use it.
  `mark.set` only reads a position and keeps `load`. After every command
  the session's `note_reads` hands the kept reads to `Watch::note_read`,
  before the watch syncs, so `Watch` is not threaded through the callers.
* **A spent record is the right one.** `event_is_stale` removes a record
  through `spend`, only while its `began` is still the one judged; the
  grace-expired removal the same.
* **Hash only when watched.** `parse_stamped` takes `watched`: no `Read`
  (so no hash) when nothing watches. `Open` knows it
  (`set_watching`, set by `Session::set_change_poster`); `doc.reload`
  asks `Watch::is_active`. A watched racy read is hashed once.
* No unit tests of its own were added; the writer's tests cover each.
* Orchestrator, 2026-12-17: `xtask red` showed 3bdcf25e red (six
  tests); `ci --affected` passed. Merged.
