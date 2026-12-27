# A document that another program holds a lease on does not hold the viewer

As a reader of files that a file server shares
I want pathlamp to go on when the server does not give a file back
so that opening or reloading it cannot stop the viewer.

## Refinement

* **Found 2026-12-27** by the review of project-files-looked-at-first; older. A document is opened by an open that waits
  (`read_bytes` in `crates/pathlamp-core/src/commands/doc.rs`), since the reader may have typed the name of a pipe. When
  another process holds a lease on the file and keeps it, that waits on the main loop until the system takes the lease back,
  45 seconds as Linux is set. The settings files and what a walk finds are waited for at most two seconds.
* **Settled 2026-12-27:**
  * `doc.open` and every reload open a document as the helper does (`regular::open_within`): without waiting, tried again for two
    seconds in all, and then it is 1003 `doc.unreadable` with a message that another program holds the file and has not given it back.
    One command that opens several documents shares the two seconds.
  * A path that is a named pipe when it is looked at is opened as now, and waited for: the reader typed it. When something else is there at
    the open than was looked at, it is an error.
  * The two seconds are on the main loop. That is more than a frame, and bounded; reading beside the loop is
    [large-file-parsed-beside-the-loop](large-file-parsed-beside-the-loop.md).
  * After a reload that failed so the document stays as it was, and the message line says why; the next change on disk or the
    reader's own reload tries again.

* **Settled after the tests, 2026-12-27:** each document that changes on disk is a reload of its own, with two seconds of its own;
  `pathlamp -F` opens a file twice and may take four. The files that `sym.definition` and the other symbol commands read for one
  question share the two seconds. A link to a document that is held is not a broken link. The message after a change on
  disk needs a change in pathlamp-tui (`reload.rs`) as well.

## Acceptance criteria

- [x] `doc.open` and a reload of a file whose lease is kept answer within three seconds with an error that names the reason,
      and the viewer goes on; the document that was there stays.
- [x] A lease that is given back is waited for, and the document opens without a message.
- [x] A pipe that the reader typed opens as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-platform, a little of pathlamp-tui. **Split roles** (P100). After tags-and-ignores-in-bounds, whose test helper
  for leases it uses.
* **Points:** 2. **Model:** opus.

**Verified 2026-12-27:** 1 red commit proven (23 tests). What one command opens shares two seconds (`regular::with_time_of_its_own`), its settings files included; ten rounds of the timing tests passed. Left as it is: when a plain file takes the place of a typed pipe just before a session that streams opens it, the file is streamed. Full `ci` of the five joined (10daff0e): passed, 12,811 tests.
