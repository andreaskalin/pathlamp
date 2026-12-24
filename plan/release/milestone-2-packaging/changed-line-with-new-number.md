# A line that changed and moved is found again

As a reader of a file that an agent edits
I want my place kept when my line is changed and lines are added above it
so that I do not have to look for it.

## Refinement

* **Found 2026-12-24** by typed-place-after-resize: a line whose text changed is
  looked for only at its old number (`changed` in
  `crates/pathlamp-nav/src/anchor.rs`). When lines were added or removed above it
  too, the place goes to the old number. In random edits this was behind most of
  the wrong places left.
* Direction: try the number moved by what was added or removed above as well.

## Acceptance criteria

- [x] A place in a changed line with lines added or removed above it keeps its
      character; another record that looks alike is not taken for it.
- [x] A property test: lines added above and one change in the line.

## Execution notes

* **Crates:** pathlamp-nav. **Split roles** (P100). After
  typed-place-after-resize.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* Red: `changed_line_moved.rs` (pathlamp-nav) and
  `reload_changed_moved_line.rs` (pathlamp-tui). Guards:
  `changed_line_moved_guards.rs`, and the cost in
  `changed_line_moved_budget.rs` (10 times its reference in a debug build
  before the story, 9 in a release build; the bound is 40).
* The expected lines are all ones the present sameness rule accepts when
  they keep their number (probed with unshifted variants of the
  fixtures; not the heading case or the property). What is missing is
  where to look.
* Lines added right above the changed line: the nearest certainly kept
  line above (`Lines::expected`) then gives the wrong number, and the one
  below the right one.
* The line with the old number can be a new one that passes as the same
  line (the invoice to Rob): it must lose to the line that holds all of
  the old one.
* **Not decided by a test:** two new lines, at the old number and at the
  moved one, that have about as much of the old line each; lines added
  between two changed lines of a block, so that they moved differently; a
  removed line whose similar neighbour changed in the same edit; a changed
  line in a block moved to another part of the file.

## Settled by the orchestrator (2026-12-24)

* The candidates are the old number, the number moved by what was added or removed
  above, and the one moved by the kept line below; each must pass the rule for the
  same line. The one with the most in common is taken; on a tie the one between
  the kept neighbours, then the moved number.
* A block whose lines moved by different amounts, and a changed line in a block
  moved elsewhere in the file: not promised; the place is told as today.
* A removed line whose similar neighbour changed in the same edit: either answer.

## Implementer's notes (2026-12-24)

* **Where a changed line is looked for** (`Lines::in_its_place`): as far from
  the nearest certainly kept line above as it was, as far from the nearest one
  below, right below the one above, and at its old number. Each must pass the
  rule for the same line; the most bytes in common wins, then the one between
  the kept lines, then this order. The end of the text counts as a kept line.
* **Right below the kept line above** is one more than was settled. The property
  needs it: everything between the two removed, and lines added at the end, so
  that nothing below tells.
* **The exact stage** gives way when the line is changed somewhere else and the
  one at the old offset is another old line (records of equal length).
* **Tried and left:** choosing by what is not shared with the neighbours (more
  records right before and wrong after); every line in the first eight between the
  kept ones (breaks `re_anchor_location_returns_the_stage_of_the_place` and the
  budget for replaced lines).
* **Four tests of others fail and were not edited. To be decided:**
  * `a_record_is_changed_and_records_are_added_above_it`
    (`changed_line_moved.rs`): a mistake in the fixture. It looks for
    "cache 25", but its record 25 says "index 25"; with that word it passes.
  * `a_snippet_inside_a_longer_line_is_not_an_occurrence` (`anchor.rs`):
    "alpha" is now found in the new "alpha beta" two lines further down, by
    the settled rule the same line, changed.
  * `after_a_reload_that_inserted_a_key_above_the_place_is_on_the_key_it_was_on`
    and `after_a_reload_the_place_is_on_the_deep_key_it_was_on`
    (`data_outline.rs` in pathlamp-core): they use a changed line that moved to
    reach the heading stage. It is found by its text now, on the reader's own
    line instead of the start of its key.
  * The last three pass if a line elsewhere than the old number must have 16
    bytes in common. That loses places in short lines, such as a box ticked in
    `- [x] call Bob`: 9 % of the places in changed lines lost, not 4 %.
* **Probe**, random edits, 1.8 million texts, places in changed lines: right
  53 % before and 93 % after, lost 43 % and 4 %, wrong 0.6 % and 0.4 %. Of
  places in removed lines 1.0 % were taken for another line, now 1.7 %.
* **Left:** a line that looks alike and has more of the old text than the
  changed line is taken for it (short tasks, records).

**By the orchestrator (2026-12-24):** four tests changed. The writer's record test
looked for a word its fixture did not have. `anchor.rs` and two tests of
`data_outline.rs` (pathlamp-core) had a line that is now found, changed and moved,
on the way to what they are about; their lines are replaced by others now. The
fourth place looked at (right below the kept line above) is accepted. No floor of
16 bytes: it would lose 9 % of the places instead of 4 %.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 3 of 3; full `xtask ci` passed; the implementer's probe of 1.8
million texts: 93 % of the places in changed lines right, 53 % before, 128 places
right before and wrong now. No separate review: for the daily one.
