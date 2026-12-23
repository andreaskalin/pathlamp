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

- [x] In a results list and a directory listing whose entries wrap, `j` and
      `k`, with and without a count, move by entry, and the whole entry is
      shown where it fits.
- [x] Enter, the preview and the highlight are of the entry the cursor is on,
      whichever of its rows it was put on by a click or by paging.
- [x] A markdown, source or text document moves by row as before.
- [x] The commands' descriptions say what a step is.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-layout. **Split roles** (P100).
  Reviewed before its merge, as every change of the view.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

Tests: `crates/pathlamp-tui/tests/list_cursor.rs`. No existing test was
changed: the directory tests already step by entry, and none pins
stepping by row in a results list.

### Today

* `j` and `k` are `view.scroll unit=line count=±1`. The wheel over the
  document goes the same way (`view.record_step`, which outside a table
  is that scroll), and so does the wheel over the focused `dir` pane.
* **Results documents wrap** (option `view.wrap`, default true), and
  `j` moves a row.
* **A directory starts cut.** After `view.wrap` its names wrap, in the
  document view and in the `dir` pane, and `j` already moves by entry
  (`entry_delta` in `motion.rs`). It puts the cursor on the entry's
  first row and does not scroll for the rest, so an entry at the bottom
  of the screen shows cut; an entry taller than the screen is stepped
  past, its end never shown by `j`.
* **The other panes cut their rows** (contents, history), and `j` there
  is `view.goto target=heading` or `pane.move`: one entry a step
  already. The `results` pane draws nothing.
* **Lines that belong to no entry** (a file's name over its hits, the
  notices such as `not listed: ...` and `no changes`) are each a source
  line, and `j` stops on each. Kept: in a list an entry is a source
  line.
* A click on a later row of a results line follows that line's link;
  `view.cursor line=` puts the cursor on an entry's first row. A later
  row is reached by paging, `G` and search. The document view draws the
  overlay on the cursor's row alone, the `dir` pane on the whole entry.

### Rules the tests hold

* A step is an entry (a source line) in a results document and a
  directory. After it, every row of the entry is on the screen when the
  entry fits.
* From a later row of an entry that fits, `j` is the next entry and `k`
  the previous one. No reason was found for `k` to stop at the entry's
  own first row first: the entry shows whole.
* **An entry taller than the view** is read like text. `j` onto it from
  above shows its start, and each further `j` scrolls on in the entry
  until its end has shown; the next `j` is the next entry. `k` from
  below shows its end first and goes back to its start, then steps.
* **A count is that many presses**, through a tall entry too, so that
  `n` times `j` is `j` with count `n`. Where every entry fits, that is
  `n` entries.
* Paging, `gg`, `G`, search, `view.cursor` and clicks are as before;
  text, markdown, source and help move by row.

## Settled by the orchestrator (2026-12-23)

* The rules above hold. The mouse wheel runs the command `j` runs and steps
  entries too, as it does in a wrapped directory already; "the mouse as
  before" is about clicks.
* The row highlighted stays the cursor's row in the document view.
* With the column cursor on, `j` is `view.goto target=row` and stays by row:
  that mode reads characters, also in a list.

**Verified (orchestrator, 2026-12-23):** `xtask red` 2 of 2; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer. An opus review
compared 33,600 random steps in documents that are not lists with `main`: no
difference; in lists 1,641 random cases held the rules. It found a subtraction
below zero in a view with no document rows (a script only; fixed, red test
first) and an older fault filed as back-keeps-cursor-entry. Known and kept:
from an entry that paging left cut at the bottom, `j` goes on to the next
entry, so the cut row is seen with `k` only; a first count over 100,000
unmeasured entries costs what `G` does, about 0.8 s.
