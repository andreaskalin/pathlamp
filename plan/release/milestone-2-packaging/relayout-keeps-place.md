# Laying the document out again keeps the place

As a reader in a git work tree
I want change marks and options to leave my place alone
so that a reload does not move me a moment later.

## Refinement

* **Found 2026-12-19** by the day's review; older than that day.
* A new revision has no change marks until its `git.marks` job ends. Then
  `relayout_in_place` (`crates/pathlamp-tui/src/view.rs`, about line 1791,
  from `marks.rs`) puts the top and the cursor on the first rows of their
  source lines. So the place that a reload kept is lost when the marks
  come, in a repository where a git command was used and the file has
  changes. Proven: wrapped text goes from top 25 to 24; one-line JSON
  shown formatted from (90, 92) to the top of the file.
* `view.line_numbers` goes the same way; from the code also
  `view.join_lines`, `tabs.width` and the option `view.wrap`.
* With the column cursor on, the first reload at the top of `t.csv`
  (40x12) moves top and cursor from (0, 1) to (1, 2).
* Two smaller cases of the same kind: the sideways scroll is set to 0
  when a formatting job ends (`apply_document_format`), and a resize
  while that job runs uses a row of the old width.

## Acceptance criteria

- [ ] Marks that arrive after a reload move neither cursor, top nor
      screen, for wrapped text and for formatted JSON.
- [ ] Toggling line numbers keeps the cursor on its text and its row of
      the screen.
- [ ] The sideways scroll is kept when a formatting job ends after a
      reload.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  reload-place-markdown.
* **Points:** 5. **Model:** sonnet (writer), sonnet (implementer).
