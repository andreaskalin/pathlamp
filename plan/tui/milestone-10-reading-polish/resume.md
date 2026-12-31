# Resume where I was

As a reader who pressed `q` by accident
I want to come back to the document, the place and the history I had
so that I lose nothing.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Resume where I was** (persistent sessions): after a `q` pressed
  by accident, or the next morning, come back to the document, the
  place in it and the history I had. Wanted by Andreas (2026-10-12).
  The pieces exist: a `Location` carries `view` (`top_line`,
  `hscroll`) and an anchor for finding the place again in a file that
  changed, and history and marks are made of locations. What it needs
  is a state file per project (or per directory pathlamp was started
  in) under the state directory, written on quit and on a timer, and a
  way back in: `pathlamp --resume` (or `pathlamp` with no file), and
  perhaps a "reopen last" on the first screen. To decide then: what a
  session is keyed by, whether marks and the search history come
  along, and whether `q` on a session with history should ask or
  just be undoable this way. Waits only for its turn; nothing blocks
  it.

* Before it starts, Andreas decides the questions above. Proposed: a
  session is kept per project, opened with `--resume`, `q` does not ask,
  and marks come along.

## Acceptance criteria

- [ ] After `q`, `pathlamp --resume` in the same project opens the same
      document at the same place with its history.
- [ ] A file that has changed or is gone does not stop the rest from
      coming back.
- [ ] A damaged state file is told of and passed over; the file is
      readable by its owner only.

## Execution notes

* **Crates:** pathlamp-core, pathlamp, pathlamp-tui.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** opus.

## Adjusted (2026-12-31, against the code)

* **Read, what exists.** `state.rs` reads and writes one private file for each project, with a lock, and keeps and tells of a damaged one. Bookmarks, visited files (`commands/visited.rs`) and search history use it. History is a list of at most 1,000 `Location`s and an index (`crates/pathlamp-nav/src/lib.rs:103`).
* **Marks are not kept today** (`crates/pathlamp-nav/src/marks.rs:19`, in memory only); bookmarks are.
* **Depends on core 7:** every-place-is-that-place changes what a history entry and a mark hold. A file written before it would have rows in it that no longer mean anything.
* **Design notes**
  * Saved: paths, places, history with its index, marks. No text of a file, and nothing that is typed.
  * **Not saved:** standard input, pipes, and what is made by the program (help, results, git). Such an entry is left out, and the index moves to the nearest one that is kept.
  * **When:** at `q`, and by a job at most every 30 seconds when something changed. **Not** at a signal: that cleanup runs on a thread of its own, without the session (`crates/pathlamp/src/viewer.rs:451`). After SIGHUP or a crash up to 30 seconds are lost.
  * **Two sessions in one project** must not write over each other. One entry for each session, the ten newest kept; `--resume` takes the one saved last whose program is no longer running.
  * **Safety:** each file is opened by the usual way (`check_untyped`), so a path that has become a device or a pipe is not read. Only the current document is opened at once; the others when they are gone to.

**Part 1, a session is saved and brought back by command (5 points, core):**

- [ ] `session.save` writes, and `session.resume` in a new session of the same project gives the document, the place, the history with its index, and the marks.
- [ ] A changed file is found again by its anchor, as after a reload. One that is gone is left out, and told of when it was the current one.
- [ ] A damaged file is kept aside, told of and passed over; the file is for its owner only.
- [ ] Two sessions of one project do not lose each other's entries.
- [ ] Without a state directory nothing is written and `session.resume` says why (an error, nothing changes).

**Part 2, `--resume` (3 points, pathlamp and pathlamp-tui):**

- [ ] `q`, then `pathlamp --resume`, gives the same screen on a terminal of the same size, and the same place on another.
- [ ] It is saved by itself at `q`, and at most every 30 seconds; the loop never waits for the disk.
- [ ] With nothing saved, pathlamp starts as without the flag and says so. `--resume FILE` is refused.
- [ ] An option turns the saving off: `session.keep`, on by default. The guide says what is saved and where.

* **Crates:** 1: core, nav. 2: pathlamp, pathlamp-tui, config. **Contract:** two commands. **Split roles:** no; if part 2 needs the main loop changed for its timer, yes. **Model:** opus (ambiguous design; part 2 is near the signals).
