# A click in a long line leaves the view where it is

As a reader deep in a long paragraph or a tall table row
I want a click to put the cursor where I clicked
so that the text I read does not move away.

## Refinement

* **Found 2026-12-26** by the review of table-padding-cost; older. With the view some screen lines
  down in a line that wraps into more than a screen, a plain click moves the view to the first
  screen line of that line (from line 38 to line 1 in the case seen). It happens in a long `.txt`
  line, a long markdown paragraph and a tall table row, with the column cursor off; with it on, the
  click stays put.
* Settled, as vim does: a click never scrolls. The cursor goes to what was clicked.
* The same place in a tall table row over a resize: the view keeps the number of the screen line in
  the row, not the text, when the new width gives the columns another cap (100 to 250 columns went
  from the word 630 to the word 1,120; back at 100 it was right again). Look at it with this story:
  the text at the top should stay, as in a paragraph. If that is more than a small change, split it
  off.
* **Settled 2026-12-28, after the tests** (contract, the orchestrator):
  * `view.cursor` takes `index`: the layout line, from 0, as its result gives it. It becomes the current line, and nothing scrolls when it is on the screen; else as far as `line` does. With `line` or `col` beside it: an
    error of the parameters (-32602 `view.cursor_params`). A click without the column cursor sends it, on every row, also at the edge of the screen where the scroll margin moved the view, and in the directory pane.
  * The top after a resize with another cap could not be made to fail, at many widths, depths and row counts: the text of the cursor's row stays where it is, in a table as in a paragraph. Mended since by another
    story, or seen wrongly; the guard `tall_row_resize_guards.rs` holds it.
  * **Review 2026-12-28** (opus; 126,000 random clicks): none scrolls with the column cursor off. With it on, a click on a row without a character (the rule of a table, a blank row) goes to the nearest one, and scrolls when that is off
    the screen; older. Settled: then the row clicked becomes current and nothing scrolls. One case of the directory pane is a story of its own, pane-click-keeps-its-listing.

## Acceptance criteria

- [x] A click on any screen line of a line taller than the screen leaves the view where it is, in a
      `.txt` file, a markdown paragraph and a table row, with the column cursor on and off.
- [x] After a resize that changes the cap of a table's columns, the top of the view is in the same
      text as before.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After table-padding-cost. Opus review: it
  changes the view.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Verified

Merged 2026-12-28 (1273c877). Red proven: ee147eea (4 tests), e0fcca6f (10), e5b0fa75, 7e526c00. An opus review with 126,000 random clicks, and 72,000 on the finished code: none scrolls, but for one report in a window of 2x4 cells that did not come back and was there before the review's mends. The second criterion held before the story; `tall_row_resize_guards.rs` keeps it. Full `ci`: 13,931 passed, 0 failed.
