# A click keeps the rows of a pane whose listing has changed, with wrapped names too

As a reader with long file names wrapped in the directory pane
I want a click to leave the rows where they are, although a file has come or gone since
so that a second click is on the same entry.

## Refinement

* **Found 2026-12-28** by the review of pane-click-keeps-its-listing. The pane has `view.wrap` on, shows f10 at its top and has no focus; a file `f12a…` whose name takes several rows is created; a click on row 6 selects f16, as it should, but the pane moves by two rows, and the second click on row 6 selects f14.
  With a name of one row it is right. Before that story it was worse: the first click selected the wrong file.
* **Cause:** `back_to_place` in `crates/pathlamp-tui/src/mouse.rs` moves the top by as many source lines as the entry clicked has moved; an entry of several rows counts as one.
* **Settled:** the entry clicked stays on the row clicked, whatever came or went above it, except where the start or the end of the listing prevents it.

* **Tests written 2026-12-28** (branch `rel5-wrapped-listing`, `crates/pathlamp-tui/tests/pane_click_listing_wrapped.rs`): 528e51cf (red, 3 tests), 1b2e54e8 (guards, 7), read and approved by the orchestrator; proven red; three runs in a row are not done. What comes or goes above the pane's top is right already; only entries of several rows between the top and the entry clicked are not.
  The test writer met all ten by moving the top by rows and not by source lines: the entry's first row in the new layout, and the offset of the row clicked in it.
* **Settled then:** an entry that is cut off at the pane's lower edge stays there when it is clicked; the pane does not scroll to show all of it.

## Acceptance criteria

- [x] An entry of one row and of several, added or removed, above the top, and between the top and the entry clicked: the entry clicked is selected and on the row clicked, and a second click selects it again.
- [x] Without a change of the listing everything is as before (the tests `pane_click_listing*` in `crates/pathlamp-tui/tests`).

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet (well specified; no criterion for opus).

## Verified

Merged 2026-12-29 (0071fee2a). Red proven: 528e51cf (3 tests), 94fa782c (1). The top of the pane is found by rows, with the rows of the entry above the one clicked (`back_to_place` in `crates/pathlamp-tui/src/mouse.rs`). Random clicks: 7,189 by the implementer (the old code fails in 95), some 2,000 cases by a fresh review with folders, sideways scroll and listings of up to 12,000 files: no fault. Full `ci`: 14,126 passed, 0 failed.
