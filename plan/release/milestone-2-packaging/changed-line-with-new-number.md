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
