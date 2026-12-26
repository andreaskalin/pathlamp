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
