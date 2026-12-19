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

## As built (2026-12-19)

Not finished: two of the acceptance tests contradict an older one (below).

* **The rule**, in `Lines::settled` (`crates/pathlamp-nav/src/lines.rs`),
  which had asked for eight lines in common on either side:
  * A line in common at the top of both texts, whose neighbour below is
    too, keeps its number. This comes first.
  * A line in common at the bottom, whose neighbour above is too, moves
    with the end of the text, when one block added or removed is all that
    changed. With more than one change eight lines above it must be in
    common: fewer can be the end of a block added below the reader that
    ends the same.
  * Nothing else is special. Such a place agrees on both sides, so a twin
    could only have more lines. The ranking and `belongs_to_another` are
    unchanged.
* **Why the bottom differs.** Taking it like the top, whatever else
  changed, made the history worse: 851 wrong places, not 838.
* **History replay.** The review's choice of files is not recorded, so
  246 files were replayed, at most 60 revisions each: 112 609 lines near
  a change. Wrong before 838, 163 of them right before
  reanchor-repeated-line; after 835 and 157.
* **Open: the last line in common at the top.** The blank line after a
  function, or the last line of a YAML item, has another line below it
  once a block is added there, so the rule above does not hold it. The
  tests for a block or a copy added below (`twin_beside.rs`, and the
  blank line in `reanchor_twin_below.rs`) want it to stay. The property
  `an_edit_away_from_a_repeated_line_and_its_neighbours_lands_on_the_same_line`
  in `anchor.rs` wants it to move. With `- item`, `x`, `end`, `}` and the
  first three lines added once more, the two texts are the same whether
  the copy was added above `end` or right below it; the property asks for
  the second `end`, the test of a copy for the first.
* **Tried for it:** keeping every line in common at the top when one
  block is all that changed. All tests of this story pass, the property
  fails, and the history gives 795 wrong, 89 of them right before.
* **What still goes wrong most** is that same question where more than
  one thing changed: 400 of the 835 are a line, mostly a blank one, with
  something added right below it that ends in the same line. The line
  above it is unchanged, but the twin at the end of the addition has the
  old line below it too, and so agrees on both sides.
