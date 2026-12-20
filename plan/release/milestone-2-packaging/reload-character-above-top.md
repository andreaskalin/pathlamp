# A reload keeps the cursor on its character when lines above it go away

As a reader in the cursor mode
I want the cursor on the same word after lines above it were removed
so that a selection or a lookup starts where I was.

## Refinement

* **Found 2026-12-20** by search-return-place; older by the code
  (`main` does the same steps), not run there.
* When a reload moves the cursor's character to a row above the top of the
  screen, the cursor stays on the top row, on other text; the next new
  layout then goes to the right character. `place_column` and then `settle`
  in `show_reloaded` (`crates/pathlamp-tui/src/held.rs`).
* Seen at 25 columns by 7 rows: a markdown paragraph, the cursor in "zeta"
  on its second row, a reload with the three lines above it removed: the
  cursor is on column 39 of the line, not 16.

## Acceptance criteria

- [ ] In that case, and with lines removed inside a wrapped paragraph, the
      cursor is on its character after the reload and the character is on
      the screen.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
