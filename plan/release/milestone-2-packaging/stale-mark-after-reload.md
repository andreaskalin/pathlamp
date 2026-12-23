# A mark in a file opened again shorter stays within it after a reload

As a reader
I want a mark to take me to a place the file has
so that I see something where I land, and the tests do not fail by chance.

## Refinement

* **Found 2026-12-23** by the property `history_places_props` at 3000 cases
  (one run of three), in back-to-filtered-directory; older. The usual 256
  cases can hit it too, so it can fail a CI run by chance: **do it soon**.
* Shrunk case, in the property's commands: `Write(0, 2), Help(false),
  Goto(0, 7), Goto(0, 1), Close(0), Open(0), Cursor(1), Reload(None),
  JumpMark("'")`: `mark.jump '` ends at line 3 of a file of two lines.
  The seed line for `history_places_props.proptest-regressions`:
  `cc a7b466fac2334b5c462be3871e941c88369dfd089c7da89e1fe2a487384d6dd2`
* Likely cause (from reading, not proven): marks are not brought within a
  file that is opened again shorter, as history entries are, and the next
  `doc.reload` anchors the stale mark again at the position after the last
  line break.

## Acceptance criteria

- [ ] The case above, with the seed committed.
- [ ] A mark set by name, and `'`, in a file closed, made shorter, opened
      again and reloaded: `mark.jump` and `mark.list` give a place within it.
      A mark in an unchanged file stays exact.
- [ ] The property passes 20000 cases.

## Execution notes

* **Crates:** pathlamp-core, perhaps pathlamp-nav. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
