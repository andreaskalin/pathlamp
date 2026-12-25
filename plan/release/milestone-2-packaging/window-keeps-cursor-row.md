# The row of the cursor is kept in a large file as in a small one

As a reader who goes back to a place in a large file
I want the cursor on the row I left it on
so that the size of the file makes no difference.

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

- [ ] The seed is in the regression file and passes; a short test of its own says what went wrong.
- [ ] The property holds with 20,000 cases.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
