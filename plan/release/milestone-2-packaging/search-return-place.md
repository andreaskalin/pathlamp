# Escape from a search goes back to the place after a new layout

As a reader in the cursor mode
I want Escape to take me back to where I began a search
so that a reload or a resize while I type does not lose my place.

## Refinement

* **Found 2026-12-19** by the evening's review; older than that day.
* In the cursor mode, with a search being typed, a new layout (line
  numbers, a resize, a reload with lines added above) and then Escape or
  one more key: the cursor is two lines off and at the top of the screen.
  `Moves::row` (`crates/pathlamp-tui/src/search_mode.rs`) is a row of the
  layout from when the prompt opened. From the code, arriving change
  marks do the same.
* `docs/configuration.md` ("Files that change") promises the place.
* reload-then-command has the same point for a reload: it is done here.

## Acceptance criteria

- [ ] In each of the cases, Escape and one more typed character go from
      the text the search began at, on the same row of the screen.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
