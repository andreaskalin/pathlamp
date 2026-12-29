# A cursor taken up after a scroll is on the screen

As a reader who scrolls from a match and begins to select
I want the cursor on what I see
so that I select from there and not from a row above.

## Refinement

* Found 2026-12-29 by the implementer of drawings-on-again-after-a-reload, in the 4,957th of 5,000 cases of `pictured_paragraph_twins`; it is older than that story and has nothing to do with a definition.
* The steps, on a screen of 60 x 16 with pictures: `search.start` with the regex `x`, `view.scroll` by 7 lines, `v`. The cursor is on row 4 of the layout and the first row on the screen is 5.
* To find out first: whether it needs a formula's room, and what other ways take a cursor up (`V`, block, a click, `sel.start` as a command).

## Acceptance criteria

- [x] However a cursor is taken up after a scroll, it is on a row of the screen; one that was on the screen stays where it is.
- [x] The property holds with 5,000 cases, and the case found is a test by name.

## Execution notes

* **Crates:** pathlamp-tui.
* **Depends on:** drawings-on-again-after-a-reload.
* **Commands:** none new.
* **Points:** 1.
* **One implementer**, test-first (P129).
* **Model:** sonnet: a fault with its steps.

## As built

* Only `view.column` (`v`, `V`) could take the cursor off the screen, to a match in a drawing that begins above it. It stays on its row when that is a row of the drawing on the screen, else it takes the first row of the screen.

**Verified** 2026-12-29 by the orchestrator: the diff read; reviewed by a fresh agent, whose finding on the row is mended test-first; `red` proven (ddc1c0d9e, 6de5bb42b); 5,000 cases by the implementer; the shared `ci --affected`, 14,324 passed.
