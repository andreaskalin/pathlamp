# Closing the directory pane or the help keeps the row of a wrapped line

As a reader
I want to come back to the row I left
so that a look at the help does not move my place.

## Refinement

* **Found 2026-12-19** by the evening's review; older than that day.
* With the cursor on the fourth row of a wrapped line, `pane.open` and
  `pane.close` of the directory pane, and F1 then `q`, put it on the
  line's first row: `follow` (`crates/pathlamp-tui/src/view.rs`) takes the
  return for a jump to the session's location, the start of the line.
* The text added to `docs/configuration.md` by relayout-keeps-place
  promises the place for a pane that changes its width; it holds for the
  table of contents.

## Acceptance criteria

- [ ] Both cases bring back cursor, top and screen, also when the terminal
      was resized meanwhile (then: the same text on the same row).

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
