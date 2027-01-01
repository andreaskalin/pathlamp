# `pathlamp +/pattern` shows the file first

As a reader who opens a file at a pattern
I want to see the file while it is searched
so that a slow pattern does not look like a program that hangs.

## Refinement

* Shared design: [requests-never-hold-the-viewer](requests-never-hold-the-viewer.md); E there.
* `place` in `crates/pathlamp/src/viewer.rs` runs `search.start` before the first frame and waits without a limit. ctrl-c ends it, since the
  terminal is not taken yet.

## Acceptance criteria

- [ ] The first frame is there while the search is held, and the match is shown when it is found.
- [ ] No match gives the message it gives today.
- [ ] A pattern found at once: the first frame has the match, as today.

## Execution notes

* **Crates:** pathlamp, pathlamp-tui
* **Depends on:** request-waits-beside-the-loop
* **Points:** 2. **Model:** sonnet
