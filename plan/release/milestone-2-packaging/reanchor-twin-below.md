# A block added below like the one being read does not take the cursor

As a reader at the end of a function
I want to stay there when an agent adds a similar function below
so that new code does not carry me away from what I read.

## Refinement

* **Found 2026-12-19** by the evening's review; came with
  reanchor-repeated-line the same day.
* The cursor on the closing `}` of a function, or on the blank line after
  it; a function that ends with the same two or more lines is added
  below. After the reload the cursor is in the new function (line 59 to
  79), though neither its line nor anything above changed. Proven in the
  viewer, and in `pathlamp-nav` also for a Python method and a YAML list.
* **Cause:** both places have an equal line on each side, and then
  `Lines::find` (`crates/pathlamp-nav/src/lines.rs`) compares how many
  equal lines follow in a row. The old place has eight above and one or
  two below; its twin has eight below and the equal closing lines above.
* **Fix (direction):** a line that lies in the lines common to the top or
  the bottom of both texts has a place already: a twin must agree on more
  sides to win, not only in more lines.
* The review replayed 16 692 unchanged lines near a change of this
  repository's history against git's diff: 1953 wrong places before
  reanchor-repeated-line, 100 after it, 30 of them right before. Those
  numbers must not get worse.

## Acceptance criteria

- [ ] The cases above: the cursor, the top and the screen stay, for a block
      added below and, the other way, above.
- [ ] A property test: a block inserted anywhere beside a line, equal to
      the lines around it, leaves a line in the common top (nothing
      changed above it) on its line number.
- [ ] The tests of reanchor-repeated-line pass unedited.

## Execution notes

* **Crates:** pathlamp-nav, pathlamp-tui (a test). **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
