# In a list, j moves to the next entry

As a reader of a results list with long paths
I want one press of `j` to be one entry
so that I do not step through the rows of one.

## Refinement

* **Decided (P105, Andreas 2026-12-23).** The cursor moves by screen row, so
  in a list whose entries wrap `j` moves within an entry.
* It is for documents that are lists: `results` and `directory`, and the
  panes that show lists (contents, history). A `results` document can also
  hold lines that belong to no entry (a file's name over its hits): find out
  how such a line is stepped over or on today, and keep that.
* Paging, `gg`, `G`, a count, the mouse, search and text documents are as
  before. An entry taller than the screen must still be readable to its end:
  say in the notes how it is scrolled.

## Acceptance criteria

- [ ] In a results list and a directory listing whose entries wrap, `j` and
      `k`, with and without a count, move by entry, and the whole entry is
      shown where it fits.
- [ ] Enter, the preview and the highlight are of the entry the cursor is on,
      whichever of its rows it was put on by a click or by paging.
- [ ] A markdown, source or text document moves by row as before.
- [ ] The commands' descriptions say what a step is.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-layout. **Split roles** (P100).
  Reviewed before its merge, as every change of the view.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
