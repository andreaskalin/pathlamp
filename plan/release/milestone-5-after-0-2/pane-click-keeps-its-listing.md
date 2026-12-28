# A click in the directory pane does not scroll it when the listing is the document too

As a reader with a directory open as the document and in the pane
I want a click in the pane to leave its rows where they are
so that the second click hits what I look at.

## Refinement

* **Found 2026-12-28** by the review of click-keeps-the-view; older; seen once in some 126,000 random clicks. The same listing is open as the document and in the directory pane, which has not the focus, and the two are
  scrolled differently. A click in the pane selects the right entry, but the pane scrolls by two rows.
* To look at first: the pane takes the focus before `view.cursor index=` runs, and the index is counted from the top it had before (`pane_click` in `crates/pathlamp-tui/src/mouse.rs`). Which top holds after the change of focus?

## Acceptance criteria

- [ ] With the listing as the document and in the pane at another place, a click on any row of the pane scrolls neither; the entry clicked is selected.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After click-keeps-the-view.
* **Points:** 1. **Model:** sonnet, both.
