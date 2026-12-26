# pathlamp knows whether the terminal shows pictures

As a reader who uses several terminals
I want pathlamp to find out by itself whether pictures work
so that I see them where they do and no rubbish where they do not.

## Refinement

* `Caps` gains `images` (`none` or `kitty`) and the cell size in pixels.
  Both start as unknown, so `none`: the first frame does not wait.
* The query batch gains the graphics query (`a=q`) and `CSI 16 t`, before
  the DA1 fence. kitty and zellij 0.45.1 answered both before DA1.
* The input decoder reads the two replies. The graphics reply is an APC
  sequence, which it does not know today: an unread one would become
  keystrokes.
* **In tmux nothing is asked**: tmux takes the sequence for a title.
* The cell size comes from the reply only. The operating system's pixel
  size is 0 in zellij. Without a cell size there are no pictures.
* The cell size is asked for again after a resize: a changed font size
  changes it.
* **Contract (the orchestrator, before dispatch):** the two fields, in
  `docs/architecture.md` and in `term.caps`; an override `images` like
  those of the other capabilities.

## Acceptance criteria

- [ ] `term.caps` and `pathlamp caps` report `images` and the cell size
      with the source of each: override, query or default.
- [ ] With a terminal that answers both, `images` is `kitty`; when one is
      missing, late or an error, it is `none` (PTY test).
- [ ] With `TMUX` set no graphics sequence is written (PTY test on the
      bytes).
- [ ] No reply, whole, cut in two or malformed, ever becomes a key
      (property test).
- [ ] After a resize the new cell size is used.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui (after a resize).
* **Depends on:** drawing-study.
* **Commands:** `term.caps` (adds two fields).
* **Split roles** (P100).
* **Model:** opus.
