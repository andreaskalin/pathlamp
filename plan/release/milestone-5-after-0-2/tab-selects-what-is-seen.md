# `tab` selects a link that the reader sees

As a reader of a wide table
I want `tab` to go to a link I can see, or to show the one it goes to
so that I know what Enter will follow.

## Refinement

* **Found 2026-12-26** by the review of less-follows-links; older, in every profile. `tab` chooses among
  the links of the rows on the screen, also those beside it, in a table wider than the screen or a line
  that is not wrapped. Nothing is drawn as selected then, and in the vi and emacs profiles `enter`
  follows it.
* `visible_links` in `crates/pathlamp-tui/src/link.rs`.
* Settled: `tab` goes through the links of the rows in order, as now, and when the one it selects has no
  cell on the screen the view scrolls sideways until its first cell is seen. So every link of a wide
  table can be reached with `tab`. The scroll keeps the selection, where today a sideways scroll ends it.
* **Settled 2026-12-28, after the tests:** `tab` does not wrap at the ends, as now; there it selects the same link again and shows it if it was scrolled
  away. Only a table and a list entry can have a link beside the screen. The scroll that `tab` makes keeps the selection also where a wrapped list is laid out anew.

## Acceptance criteria

- [x] In a table wider than the screen, and in a chopped line, `tab` and `shift-tab` select each link in
      turn, and each is drawn as selected when it is.
- [x] Links that are on the screen are selected without a scroll, as now.
- [x] In the frozen first column of a table no scroll is made.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After less-follows-links.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

**Verified 2026-12-28:** 12 red tests proven, one of them a property. The view scrolls by the rule for search hits (`Columns::scroll_to`), so the link is shown whole where it fits. Two tests of `less_links_drawn.rs` used `tab` to select a link beside the screen; they
scroll back first now, and assert the same. **Accepted, by reading only:** with a record open, `tab` may scroll the table behind it. Full `ci` of the two joined (12d750c5): passed, 13,752 tests.
