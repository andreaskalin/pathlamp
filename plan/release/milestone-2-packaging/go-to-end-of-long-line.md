# `G` goes to the last row of a wrapped long line

As a reader of a file that is one long wrapped line (or a formatted
one-line JSON file)
I want `G` to show the end of the file
so that "go to the end" does not jump to the top.

## Refinement

* **Found 2026-12-14** while adjusting code 6 (question 3 in
  `plan/code/milestone-6-formatted-data/notes.md`; default taken in
  P97). `go_to_line` puts the cursor on the first row of the last
  source line; in a file of one source line that is the first row of
  the file, so `G` goes to the top. The status line shows `1/1 100%`
  wherever the reader is, which is right by source line but says
  nothing about rows.
* The fix: `G` (`view.goto target=end` or the command `G` is bound to
  in the shipped profiles; check which) goes to the last row of the
  last source line; `go_to_line` for a line number keeps the first
  row. A position by rows in the status line is a wish, not this
  story.

## Acceptance criteria

- [ ] In a document of one source line wrapped to many rows, the end
      command puts the last row on screen and the cursor on it;
      `view.info` says so (tested through dispatch on the virtual
      client).
- [ ] In a formatted one-line JSON file the same holds.
- [ ] Going to a line number still lands on that line's first row.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 2.
* **Model:** sonnet.
