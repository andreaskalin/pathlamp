# pathlamp knows whether the terminal shows pictures

As a reader who uses several terminals
I want pathlamp to find out by itself whether pictures work
so that I see them where they do and no rubbish where they do not.

## Refinement

* `Caps` gains `images` (`none` or `kitty`) and the cell size in pixels.
  Both start as unknown, so `none`: the first frame does not wait.
* The query batch gains the graphics query (`a=q`) and `CSI 16 t`, before
  the DA1 fence. kitty and zellij 0.45.1 answered both before DA1.
* The input decoder reads the two replies. It swallows a graphics reply
  (an APC sequence) today and gives nobody its content.
* **In tmux nothing is asked**: tmux takes the sequence for a title.
* The cell size comes from the reply only. The operating system's pixel
  size is 0 in zellij. Without a cell size there are no pictures.
* The cell size is asked for again after a resize: a changed font size
  changes it.
* **Contract** (the orchestrator, 2026-12-26), in `docs/architecture.md`
  (Terminal) and `docs/command-signatures.md` (`term.caps`):
  * `Caps::images`, `none` or `kitty`, and `Caps::cell_size`, a width and a
    height in pixels or nothing; each with its `Source`. A size with a zero
    is no size.
  * `images` becomes `kitty` when the graphics query was answered `OK` and
    the cell size came, both before DA1. One alone changes nothing about
    `images`.
  * `Overrides` gets both fields. No flag and no option yet: a reader's
    switch for pictures belongs to images-in-the-terminal.
  * Asked neither with `TMUX` set, nor with a `TERM` of tmux or GNU screen
    (`tmux*`, `screen*`), as over ssh from within tmux; also when `ZELLIJ`
    is set beside it.
  * After a resize the cell size alone is asked for again, before the next
    frame, and only where `images` is `kitty` by a query. The last reply
    counts; with none the size stays. A reply nobody asked for is dropped.

## Acceptance criteria

- [ ] `term.caps` and `pathlamp caps` report `images` and the cell size
      with the source of each: override, query or default.
- [ ] With a terminal that answers both, `images` is `kitty`; when one is
      missing, late or an error, it is `none` (PTY test).
- [ ] With `TMUX` set no graphics sequence is written (PTY test on the
      bytes); nor with `TERM` `tmux-256color` or `screen`.
- [ ] No reply, whole, cut in two or malformed, ever becomes a key
      (property test).
- [ ] After a resize the new cell size is used; `images` stays.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui (after a resize).
* **Depends on:** drawing-study.
* **Commands:** `term.caps` (adds two fields).
* **Split roles** (P100).
* **Model:** opus.
