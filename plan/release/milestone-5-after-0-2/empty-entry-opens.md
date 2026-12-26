# An empty line in a list of results can be opened

As a reader who filters a file on `^$`
I want Enter on an empty entry to open the file at that line
so that a list of empty lines is of use.

## Refinement

* **Found 2026-12-25** by the review of search-finds-empty-lines. In the results of
  `search.filter_lines` (`&` in the less profile) an entry whose line is empty has its link in
  the document, but no cell to focus: Enter says "no link is focused", `tab` passes it by,
  `sel.yank target=link` is error 1002 `view.no_link`, and with only such entries `f` says that
  no link is on the screen.
* The cause is older (the pattern `\n` gives such entries too), but `^$` finds them now.
  `search.tree` does not have it: its rows begin with the line number.
* Settled by the orchestrator: an entry of a list is its whole row, as P105 has it for the
  cursor. The row of an empty entry has one cell, the first text column, which is the link's.
  What is shown does not change: no text is made up for the line.

## Acceptance criteria

- [ ] On the row of an empty entry Enter opens the file at the line; `tab` and `shift-tab` stop
      there; a click and a hint (`f`) work; `sel.yank target=link` gives the target.
- [ ] The focused link is seen on such a row, as on others.
- [ ] A list with text in every entry, and links with no text in rendered markdown, are as before.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100). After
  search-finds-empty-lines.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
