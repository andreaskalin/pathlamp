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

- [x] Marks that arrive after a reload move neither cursor, top nor
      screen, for wrapped text and for formatted JSON.
- [x] Toggling line numbers keeps the cursor on its text and its row of
      the screen.
- [x] The sideways scroll is kept when a formatting job ends after a
      reload.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  reload-place-markdown.
* **Points:** 5. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-19)

* **One way to keep a place** over a new layout of the same text:
  `crates/pathlamp-tui/src/held.rs`, with `ViewState::lay_out_in_place`
  in `view.rs`. The place is taken before anything the layout is made
  from changes, and shown after it: the cursor on its text and on its
  row of the screen, the top following from that. Where the lines break
  as before the rows are counted (as a reload did already); otherwise
  (text width, tab stops, wrapped or chopped, joined, code numbers, a
  block's mode, formatted) it is the row that shows the same text: the
  column cursor's character, the offset the cursor was placed at (a
  search match), or the start of the cursor's row.
* **No drift.** The place stays held with where it put the view. While
  the view stands there, the next new layout keeps that place, not the
  one read off the rows between, so a change and back, several options
  in one request, resizes while a terminal is dragged, and a reload
  followed by its marks and its plan in either order, end on the same
  screen. A motion, a jump or a goto ends it. This is the former
  `pending_held`, no longer only for a formatting job.
* **Who uses it:** change marks; `view.line_numbers`,
  `view.join_lines`, `view.code_line_numbers`, `tabs.width` and
  `view.wrap`; the command `view.wrap`, for the document and for a block;
  the sideways scroll that starts or stops chopping; a resize or a pane
  that changes the width; a reload; the end of a formatting job that a
  reload started; links woven in that change a height. Both views are
  kept, so marks that arrive while the directory pane has the focus
  leave the file's place alone.
* **Who does not, and why:**
  * `view.format` by the reader, `format.auto`, and the end of a job they
    started: the reader asked for other rows, so as before they start at
    the left edge, on the source line.
  * A jump, `nav.back`, opening and a search: they say where to be.
  * A resize that changes only the rows: no new layout. The top stays
    and the cursor is brought back on the screen, as before (pinned by
    `fewer_rows_keep_the_cursor_on_the_screen`).
* **The sideways scroll** is held as the reader chose it, and comes back
  where a layout between had less of it. The end of a job after a reload
  keeps it also when the reader moved meanwhile. The command `view.wrap`
  still sets it to 0.
* **The table's rule:** with the column cursor on it the session has the
  line below, so the row is counted upwards, which went over blank rows
  only. It now also goes over rows of the same block that draw no
  character.
* **Changed for the reader beyond the criteria:** a resize or a pane that
  changes the width keeps the text; before, it kept the row number, which
  far down a document showed other text.
  One existing test said the old rule and was changed:
  `after_a_relayout_the_entry_is_the_one_the_cursor_row_is_in_not_the_one_stepped_to`
  in `crates/pathlamp-tui/tests/toc_same_line.rs` (now
  `..._is_the_one_stepped_to_until_the_cursor_moves_off_it`).
* **Cost** of marks arriving (80x24, the first time after a motion and the
  best of ten, ms):

  | | release before | release after | debug before | debug after |
  |---|---|---|---|---|
  | 50 000 lines, the top | 0.4, 0.4 | 0.4, 0.4 | 2.5, 2.5 | 2.7, 2.7 |
  | 50 000 lines, page 1000 | 2.9, 1.9 | 2.9, 1.9 | 9.8, 9.8 | 9.9, 9.8 |
  | 50 000 lines, the end | 4.2, 3.2 | 5.2, 3.2 | 16, 12 | 17, 12 |
  | 16 MiB line, its start | 4.9, 4.7 | 4.7, 4.7 | 31, 31 | 31, 31 |
  | 16 MiB line, page 1000 | 6.4, 4.7 | 9.6, 7.3 | 39, 31 | 61, 46 |
  | 16 MiB line, its end | 11, 4.7 | 9.3, 7.9 | 50, 31 | 42, 34 |

  Before, the best times down the long line are of a view that had been
  thrown to its start. Nothing is measured past the screen; a view that
  is scrolled sideways measures the widest line of the document, as
  before.
* Tests of this step: `crates/pathlamp-tui/src/window_tests/relayout.rs`,
  with a sweep of every change and back over nine fixtures.

## Verified (2026-12-19)

Orchestrator: `xtask red`: 3 of 3 red commits red; `ci --affected` passed.
Reviewed before the merge: nothing against it in 315 random runs of
layout changes and motions. The change of `toc_same_line.rs` (a resize
keeps the text, not the row number) is approved: it is the story's rule.
Merged and ticked. Found beside it: reanchor-twin-below,
search-return-place, pane-close-place. `view.resize` in a 16 MiB line
takes longer than before in a debug build (32 to 65 ms, was 9 to 20);
release was not measured.
