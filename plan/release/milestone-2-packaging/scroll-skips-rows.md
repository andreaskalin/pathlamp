# Down from the first row skips two rows

As a reader
I want one press of Down to move one row
so that I never skip text near the start or end of a document.

## Refinement

* **Found 2026-11-14** by Andreas in markdown 5's demo, diagnosed the
  same day. At the top of a document, Up walks the cursor to row 1
  without scrolling (right). Then one Down scrolls the view by one row
  and puts the cursor on layout row 3: rows 1 and 2 are skipped. At the
  bottom the mirror happens with Up.
* **Cause.** The `view.scroll` handler (`codeless-tui/src/motion.rs`)
  always scrolls first; at the top `top` goes 0 → 1, and
  `kept_in_margin` then pushes the cursor to `top + margin` (margin 2).
* **Design.** `plan/tui/milestone-1-first-light/cursor-line.md`: the
  margin keeps the cursor off the edge while the viewport can still
  scroll; nothing designs a skip. Down from the top is Up's mirror: the
  cursor walks to `top + margin` first, and the view scrolls only after.
* **Fix.** When `delta > 0` and the cursor is above `top + margin`,
  move the cursor down by up to `delta` rows, to `top + margin`, and
  scroll by what is left; the mirror for `delta < 0` below
  `last row - margin`.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] From `top=0, cursor=0`, each `view.scroll unit=line count=1`
      moves the cursor one layout row (0 → 1 → 2) with `top` 0; the
      view scrolls only on the step after. Mirrored at the end.
- [ ] Property: stepping one line at a time from one end of a document
      to the other visits every layout row, in both directions.

## Execution notes

* **Crates:** codeless-tui (`motion.rs`).
* **Depends on:** none.
* **Model:** sonnet.
