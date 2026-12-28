# A click keeps the rows of a pane whose listing has changed, with wrapped names too

As a reader with long file names wrapped in the directory pane
I want a click to leave the rows where they are, although a file has come or gone since
so that a second click is on the same entry.

## Refinement

* **Found 2026-12-28** by the review of pane-click-keeps-its-listing. The pane has `view.wrap` on, shows f10 at its top and has no focus; a file `f12a…` whose name takes several rows is created; a click on row 6 selects f16, as it should, but the pane moves by two rows, and the second click on row 6 selects f14.
  With a name of one row it is right. Before that story it was worse: the first click selected the wrong file.
* **Cause:** `back_to_place` in `crates/pathlamp-tui/src/mouse.rs` moves the top by as many source lines as the entry clicked has moved; an entry of several rows counts as one.
* **Settled:** the entry clicked stays on the row clicked, whatever came or went above it, except where the start or the end of the listing prevents it.

## Acceptance criteria

- [ ] An entry of one row and of several, added or removed, above the top, and between the top and the entry clicked: the entry clicked is selected and on the row clicked, and a second click selects it again.
- [ ] Without a change of the listing everything is as before (the tests `pane_click_listing*` in `crates/pathlamp-tui/tests`).

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet, tests; opus, implementation.
