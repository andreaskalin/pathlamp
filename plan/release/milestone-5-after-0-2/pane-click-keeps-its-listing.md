# A click in the directory pane does not scroll it when the listing is the document too

As a reader with a directory open as the document and in the pane
I want a click in the pane to leave its rows where they are
so that the second click hits what I look at.

## Refinement

* **Found 2026-12-28** by the review of click-keeps-the-view; older; seen once in some 126,000 random clicks. The same listing is open as the document and in the directory pane, which has not the focus, and the two are
  scrolled differently. A click in the pane selects the right entry, but the pane scrolls by two rows.
* To look at first: the pane takes the focus before `view.cursor index=` runs, and the index is counted from the top it had before (`pane_click` in `crates/pathlamp-tui/src/mouse.rs`). Which top holds after the change of focus?
* **Cause, found 2026-12-28 by the test writer:** when the pane takes the focus, `follow` (`crates/pathlamp-tui/src/view.rs`) shows the directory in it at the session's place, which is the document's; `pane_click` has counted the entry from the pane's own top before.
  It happens at every click in an unfocused pane that is scrolled elsewhere, not only when the listing is the document: also with a file as the document, when the pane is scrolled away from that file's entry.
* **Settled (orchestrator), wider than found:** a click in the directory pane never scrolls it, whatever the document is and whether the pane has the focus. The pane keeps its own top, sideways scroll and rows; the entry clicked is selected. With the listing as the document, the area of the document is
  empty while the pane has the focus (P29), as today. The focus taken without a click (`pane.focus`, a key) goes to the document's place in the listing, as today.

## Acceptance criteria

- [x] With the listing as the document and in the pane at another place, a click on any row of the pane does not scroll the pane; the entry clicked is selected.
- [x] The same with a file of the directory as the document, and the document does not move.
- [x] `pane.focus` without a click goes where it goes today.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After click-keeps-the-view.
* **Points:** 1. **Model:** sonnet, both.

## Verified

Merged 2026-12-28 (1fb949497). Red proven: a69077ef (2 tests), b59a8681 (3), e605faae (6). Random clicks: 60,000 by the implementer, some 29,000 by an opus review that held each against `pane.focus` with `view.cursor`: none scrolls the pane while its listing is the same. A name of several rows that came since is click-in-a-changed-listing-with-wrapped-names. A click on an entry that is gone from the disk only gives the focus. Full `ci`: 13,976 passed, 0 failed.
