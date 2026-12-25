# A search cancelled after the cursor mode ended leaves no trace of the mode

As a reader who goes back to a place
I want the cursor mode to begin at the start of the line, where I left without it
so that a search I cancelled does not decide where it begins.

(Filed as "The row of the cursor is kept in a large file as in a small one": the size of the
file turned out to have nothing to do with it.)

## Refinement

* **Found 2026-12-25** by a random test, `whole_numbers_agree_with_the_whole_document_view`
  (`crates/pathlamp-tui/src/window_tests/property.rs`), in a run for editor-key, which has
  nothing to do with it (not tried on `main` without that story). The test compares the viewer
  that lays out a window of the document with one that lays out all of it.
* After a mark jump, scrolling and searches, `search.start` for a pattern without a match gives
  `Location.view` with `cursor_row: 2` in the one and with none in the other; the top line, the
  top row and the position are the same. `cursor_row` is the client's note of the screen (P107),
  so what a reader could see is a cursor on another row after Back.
* The seed: `cc 5be42980620bab951177b43aac8dd64876c95760681128984a1fa25ac255909f`, for
  `crates/pathlamp-tui/proptest-regressions/window_tests/property.txt`. It is not in the file yet,
  as it would make `main` red: it goes in with the first red commit.
* To find out: which of the two is right, and since when (back-keeps-cursor-entry, 2026-12-24,
  brought the number).

## Acceptance criteria

- [x] The seed is in the regression file and passes; a short test of its own says what went wrong.
- [x] The property holds with 20,000 cases.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-25)

* **Neither the window nor the size of the file is the cause:** a document of
  four lines shows it. The oracle of the property is an older copy of the view,
  and the two differ in a rule. Five steps are enough, the first four for the
  fault: `view.column` on, `search.start` with a match, `view.column` off,
  `search.abort`, and `search.start` without a match, whose answer shows it.
* **The cause:** `follow` in `crates/pathlamp-tui/src/view.rs`. Where a search
  begun in the cursor mode is cancelled after the mode was turned off, the view
  counts the place as told. The session still has the location of the mode,
  which has no `cursor_row`. Since c4e14f41 (2026-12-24), which rightly stopped
  telling the session the start of the line there, but stopped the rows too.
* **What a reader sees:** not a cursor on another row; the character of the
  location finds the right one. But the place counts as left in the cursor mode,
  so after Back the mode, turned on, begins on the character the search began
  at, not at the start of the line. It takes a script (or a key bound to the
  commands) that turns the mode off, or opens a pane, during the search.
* **Which is right:** the oracle about `cursor_row`, the view about the
  position: the oracle told the start of the line, against c4e14f41. The
  seed does not show that (its character is the first of the line). The
  oracle is corrected in a commit of its own.
* **Trap:** going back to the condition before c4e14f41 mends the number and
  loses the character. Only the rows are to be told.
* **Tests:** the last two of `crates/pathlamp-tui/tests/back_keeps_place_told.rs`,
  and the seed.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed, 1 of 1. One line in `follow`: the
rows are told, the character stays. The property held for 20,000 cases, in 16 processes of a
release build (143 s). `xtask ci --affected`: 432 of 432 groups of tests and every step.
