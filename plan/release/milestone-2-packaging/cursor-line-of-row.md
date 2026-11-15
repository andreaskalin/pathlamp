# The status line names the line the reader went to

As a reader
I want `nav.goto line=20` to show line 20 in the status line
so that the number I see is the number I asked for.

## Refinement

* **Found 2026-11-14** by Andreas in ext 2's demo, diagnosed the same
  day. On README.md `nav.goto line=20` shows `19/43`: lines 19 to 22
  are one reflowed paragraph, the cursor's row holds the end of line 19
  and the start of line 20, and a row reports the first source line it
  holds (`cursor_source_line`, `codeless-tui/src/view.rs`; the status
  line in `status.rs`; `view.info`'s `cursor`).
* **Fix.** The view keeps the source offset the cursor was placed at
  (a goto's offset, a search match, the column cursor's character) and
  reports that offset's line while it lies inside the cursor's row; a
  motion that moves the row drops it, and the row's first line is
  reported as now. `view.info`'s description is updated in the command
  (the reference is generated).
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] On README.md, `nav.goto line=20` then `view.info` reports
      `cursor` 20 and the status line shows `20/…`.
- [x] A row reached by scrolling reports its first line, as now.

## Execution notes

* **Crates:** codeless-tui (`view.rs`, `status.rs`, `motion.rs` only if
  needed: coordinate with scroll-skips-rows, which edits `motion.rs`).
* **Depends on:** scroll-skips-rows if both touch `motion.rs`.
* **Model:** sonnet.

## As built

* `DocView.placed` keeps `(global row, source offset)`: set by
  `show_place` (goto, search match, back/forward, wrap changes), dropped
  by `place` when the cursor's row changes, and by a restart.
  `cursor_source_line` reports the offset's line while the offset lies
  inside the cursor's row; with the column cursor on and drawn, its
  character's line is reported (clamped to the row's lines). Otherwise
  the row's first line, as before. `motion.rs` was not touched.
* The status line and `view.info` both read `cursor_source_line`, so
  they agree. `Place.drawn` became `pub(crate)`.
* The oracle needed no change (the window properties still pass).
* `back_to_the_row.rs` pinned the old line (3) for a place on line 4 of
  a joined row; it now pins the same row and the place's line (4).
* Tests: `crates/codeless-tui/tests/cursor_line_of_row.rs`, through
  `nav.goto` and `view.info`/`view.render` on a joined-paragraph fixture.
