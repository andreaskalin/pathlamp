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

- [x] The cases above: the cursor, the top and the screen stay, for a block
      added below and, the other way, above.
- [x] A property test: a block inserted anywhere beside a line, equal to
      the lines around it, leaves a line in the common top (nothing
      changed above it) on its line number.
- [x] The tests of reanchor-repeated-line pass unedited.

## Execution notes

* **Crates:** pathlamp-nav, pathlamp-tui (a test). **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-19)

* **The rule**, in `Lines::settled` (`crates/pathlamp-nav/src/lines.rs`),
  which had asked for eight lines in common on either side:
  * When one block added or removed is all that changed, every line in
    common at the top of both texts keeps its number, and any other line
    in common at the bottom moves with the end of the text. The top comes
    first: nothing above the line changed.
  * When more changed, a line at the top needs its neighbour below in
    common too, and one at the bottom eight lines above it. Fewer can be
    the end of a block added below the reader that ends the same; taking
    them anyway made the history worse (851 wrong places, not 838).
  * Any other line is found by the lines around it, as before. The
    ranking and `belongs_to_another` are unchanged.
* **A block removed right below the line**, and a line in a run of equal
  lines that grows or shrinks, follow the same rule: the line keeps its
  number. A run that lost lines keeps its first ones.
* **A last line without a line break** is in common at the top with the
  same line that has one, so text appended after it, or taken away again,
  leaves it where it is. Found by the review of this branch.
* **What it costs.** A reader on an attribute (`#[test]`) or a blank line
  stays when a block is added right below it, also when the line is
  thought of as belonging to what follows: the new test then stands under
  the reader's `#[test]`.
* **With several changes** a line with something added right below it can
  still go to the twin at the end of the addition, which has the old line
  below it too and so agrees on both sides. This is the largest class
  left in the history: 333 of 795 wrong places, mostly blank lines.
* **History replay.** The review's choice of files is not recorded, so
  246 files were replayed, at most 60 revisions each: 112 655 lines near
  a change.

  | | Wrong | Of those, right before reanchor-repeated-line |
  | --- | --- | --- |
  | before this story | 838 | 163 |
  | first version, the neighbour below always needed | 835 | 157 |
  | as built | 795 | 89 |

* **A test of reanchor-repeated-line changed**, its premise only,
  authorised by the orchestrator: the property
  `an_edit_away_from_a_repeated_line_and_its_neighbours_lands_on_the_same_line`
  in `anchor.rs`. An edit above a line can give the same text as a block
  added or removed right below it: after `x`, `end`, `}` a copy of `x`,
  `end` above the first `end` or below it is the same. There the property
  takes the line's own number or the shifted one, and nothing else.

## Verified (2026-12-19)

Orchestrator: `xtask red`: 5 of 5 red commits red; `ci --affected` passed.
Reviewed before the merge: the last line of a file without a final line
break went to the end of appended text; tests by the orchestrator
(`no_final_line_break.rs`), fixed. The evening review's examples: 22 of 22
places right. The premise of one property of `anchor.rs` was changed with
the orchestrator's leave. Merged and ticked.
