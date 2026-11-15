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

- [x] From `top=0, cursor=0`, each `view.scroll unit=line count=1`
      moves the cursor one layout row (0 → 1 → 2) with `top` 0; the
      view scrolls only on the step after. Mirrored at the end.
- [x] Property: stepping one line at a time from one end of a document
      to the other visits every layout row, in both directions.

## Execution notes

* **Crates:** codeless-tui (`motion.rs`).
* **Depends on:** none.
* **Model:** sonnet.

## As built

* `view.scroll unit=line` now calls `walked_to_margin` (`motion.rs`)
  before it scrolls. Down: a cursor above `top + margin` moves down by
  up to `delta` rows, as far as `top + margin`. Up: a cursor below
  `last row - margin` moves up by up to `|delta|` rows, as far as that.
  The view scrolls by what is left of `delta`. `half_page` and `page`
  are unchanged: the story's rule is about one-row steps skipping rows,
  and a page already moves the cursor by a page.
* A count above 1 follows the same rule (`view.scroll unit=line
  count=7` from the top moves the cursor 2 rows and the view 5).
* The window tests' frozen oracle (`window_tests/oracle/motion.rs`) got
  the same rule in its own commit, so the windowed view and the oracle
  still agree; the properties are untouched.
* Tests that pressed `j` (or a wheel tick) once from the top and
  expected the view to scroll now press it three times, or use a count
  that is 2 higher (the default margin). The `scrolling.rs` window test
  ends a direction on a step that moves neither the top nor the cursor.
* Property: `crates/codeless-tui/tests/scroll_visits_rows.rs`.
