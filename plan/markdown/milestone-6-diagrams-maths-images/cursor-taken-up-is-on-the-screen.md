# A cursor taken up after a scroll is on the screen

As a reader who scrolls from a match and begins to select
I want the cursor on what I see
so that I select from there and not from a row above.

## Refinement

* Found 2026-12-29 by the implementer of drawings-on-again-after-a-reload, in the 4,957th of 5,000 cases of `pictured_paragraph_twins`; it is older than that story and has nothing to do with a definition.
* The steps, on a screen of 60 x 16 with pictures: `search.start` with the regex `x`, `view.scroll` by 7 lines, `v`. The cursor is on row 4 of the layout and the first row on the screen is 5.
* To find out first: whether it needs a formula's room, and what other ways take a cursor up (`V`, block, a click, `sel.start` as a command).

## Acceptance criteria

- [ ] However a cursor is taken up after a scroll, it is on a row of the screen; one that was on the screen stays where it is.
- [ ] The property holds with 5,000 cases, and the case found is a test by name.

## Execution notes

* **Crates:** pathlamp-tui.
* **Depends on:** drawings-on-again-after-a-reload.
* **Commands:** none new.
* **Points:** 1.
* **One implementer**, test-first (P129).
* **Model:** sonnet: a fault with its steps.
