# Closing the directory pane or the help keeps the row of a wrapped line

As a reader
I want to come back to the row I left
so that a look at the help does not move my place.

## Refinement

* **Found 2026-12-19** by the evening's review; older than that day.
* With the cursor on the fourth row of a wrapped line, `pane.open` and
  `pane.close` of the directory pane, and F1 then `q`, put it on the
  line's first row: `follow` (`crates/pathlamp-tui/src/view.rs`) takes the
  return for a jump to the session's location, the start of the line.
* The text added to `docs/configuration.md` by relayout-keeps-place
  promises the place for a pane that changes its width; it holds for the
  table of contents.

## Acceptance criteria

- [x] Both cases bring back cursor, top and screen, also when the terminal
      was resized meanwhile (then: the same text on the same row).

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 5 (2 before its special cases). **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-20)

* **The way back is told from a jump by the history**
  (`crates/pathlamp-tui/src/away.rs`): when the session goes to the help
  or to the pane's listing, the view keeps which history entry the file's
  location is and what it says. Being at that entry at that location again
  is the way back, by `nav.back`, `nav.forward` or closing the pane (which
  pushes an entry of its own). Anything else is a jump, also one to the
  line left. The place ends when a document is shown in the area again,
  used or not.
* **The place is the one of `held.rs`.** The directory pane leaves the
  file in the area, so its view stands on the place over every layout
  meanwhile and is simply not moved. The help takes the area: the
  `HeldPlace` is put aside with its text, and shown by `show_again`, or by
  `show_reloaded` when the text is another by then.
* **A reload while the pane has the focus:** the way back goes to the line
  the session found again for the entry left. Before, it was the old line
  number, and an error when the file had become shorter than that.
* **The cursor mode** ends as before, but its character stays the text of
  the place (`DocView::end_column`); so the row of a wrapped table cell
  is right, and a resize keeps the word. Other panes and prompts that end
  the mode are as they were.
* **Changed for the reader beyond the criterion:** the record view is
  still shown after the pane; a motion sent in one request with closing the
  pane is no longer lost; with the terminal made lower while the help is
  shown, the text left is shown, where a resize alone moves the cursor to
  the nearest row that is left.
* **As before:** leaving the help, like leaving any document, ends
  `view.wrap` and `view.format` as chosen for it; then the cursor is on its
  text and its row of the screen, in the rows shown then. `nav.back` after
  any other jump shows the line's first row. A listing shown in the
  document area, with no pane, is a document like any other.
* **Not met:**
  * With a full history (1000 entries) and a search accepted inside the
    help the way back is missed: the line's first row, as before this
    story.
  * After a search cancelled with the cursor mode off the return goes to
    the session's line, a row from where the view stood
    (search-place-mode-off).
* Tests of this step: `pane_close_place_cases.rs` and, for change marks,
  `pane_close_place_marks.rs` in `crates/pathlamp-tui/tests`.

## Verified (2026-12-20)

Orchestrator: `xtask red`: 8 of 8 red commits red; `ci --affected` passed.
Reviewed before the merge: no old place comes back; of 140 random runs that
differ from `main` about 25 were read and the rest sorted by script, and the
branch was right in nearly all. The review's one gap, a save without a change
while the help is shown, is fixed. Filed: history-pane-stale-entry and
toc-blank-after-dir-pane. Merged and ticked.
