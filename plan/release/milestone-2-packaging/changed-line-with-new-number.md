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

- [ ] A place in a changed line with lines added or removed above it keeps its
      character; another record that looks alike is not taken for it.
- [ ] A property test: lines added above and one change in the line.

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
