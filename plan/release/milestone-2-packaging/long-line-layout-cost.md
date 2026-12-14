# A very long line does not stall the viewer

As a reader who opens a log or a minified file of several megabytes
on one line
I want the viewer to show its first screen within a frame
so that a long line never freezes the screen for seconds.

## Refinement

* **Found 2026-12-14** by code 6's format-large-job, measuring a
  one-line file opened as written (not formatted), wrapped, debug /
  release: 1 MiB 467 ms / 109 ms, 4 MiB 1.9 s / 0.46 s, 16 MiB 7.9 s /
  1.9 s. Turning wrap on or off costs the same again; a scroll after
  it is 1.7 ms. The numbers are in
  `plan/code/milestone-6-formatted-data/notes.md` ("Measured by
  format-large-job").
* **Why:** a source line is one block, and the layout lays a block
  out whole (`crates/pathlamp-layout`, `build_block`; the viewer's
  window in `crates/pathlamp-tui/src/window.rs` works by block). A
  line of N bytes costs O(N) on the main loop before anything is
  drawn, which breaks the hard rule that no command blocks the main
  loop for longer than a frame.
* The same limit caps formatting: `format.max_line` defaults to
  64 KiB because a formatted line is laid out whole too (code 6,
  format-large-job). A fix here lets that cap rise.
* **Adjust before dispatch** (a strong model, against the code): the
  likely shape is laying out only the rows of a long block that the
  window needs (a block's rows by range, as `layout_window` does for
  blocks), with heights from a cheap count. Split if over 8 points.

## Acceptance criteria

- [ ] A budget test: opening a 16 MiB one-line file wrapped, and
      turning wrap off and on, each take under a frame's budget in a
      release build (the bound loose enough for a debug build, as the
      other budget tests are).
- [ ] Every row still maps to its source (the layout's map
      properties hold for a window into a long line).

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui.
* **Points:** 5 (to be adjusted).
* **Split roles:** yes (layout's source mapping).
* **Model:** opus.
