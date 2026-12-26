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

- [x] On the row of an empty entry Enter opens the file at the line; `tab` and `shift-tab` stop
      there; a click and a hint (`f`) work; `sel.yank target=link` gives the target.
- [x] The focused link is seen on such a row, as on others.
- [x] A list with text in every entry, and links with no text in rendered markdown, are as before.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100). After
  search-finds-empty-lines.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-26)

* `DocView::empty_entry` in `crates/pathlamp-tui/src/link.rs` is the one place that knows of the
  cell; stepping, following, hints, clicks and drawing read it. The laid-out text has no cell, so
  nothing copies, searches or measures it.
* An entry of only zero-width characters has the cell too. Not so a file name of only such
  characters below an expanded directory: noted in the code, not worth a story.
* The orchestrator mended two premises in the writer's tests: a list of results cannot be shown
  without wrapping today (wrap-off-in-results), and the first step in the list is to entry 1.
* Also found: filter-key-asks.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 3 of 3; `ci --affected` passed, and after
it only a comment changed; an opus review before the merge compared some 120,000 random steps with
0.2.0 and with the same list without empty entries: no fault but the file name above.
