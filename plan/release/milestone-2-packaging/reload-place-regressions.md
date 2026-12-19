# The place held over a reload is cheap, and gives way to a jump

As a reader following an agent's changes
I want a reload that jumps to the change to show the change
so that keeping my place never hides what I follow, or makes me wait.

## Refinement

* **Found 2026-12-19** by the day's review; both came with
  reload-keeps-screen the same day.
* **A jump after the reload:** with `user.follow` on, a change to the
  open file causes a reload and then a jump to the changed line, and the
  view catches up once after both. `follow` (`crates/pathlamp-tui/src/view.rs`,
  about lines 1962 and 2026) takes that for a plain reload and puts the
  old cursor's row and screen row on the new line. Proven with wrapped
  lines: the start of the changed line is above the screen (4 of 4 runs;
  before the story it was the first row). The same holds for any command
  that reloads and then jumps.
* **A long last line:** `show_held` asks `locate_from(line + 1)`. With the
  cursor on the last source line there is none, and the window grows
  until it holds every piece of that line. One `doc.reload`, release
  build: 85 ms for a last line of 1 MB, 348 ms for 4 MB, 1.45 s for 16 MB;
  13, 18 and 38 ms when a short line follows. Debug: 0.5, 2.1 and 8.5 s;
  40, 51 and 103 ms before the story. It breaks the rule that no command
  blocks the loop longer than a frame, at every save.

## Acceptance criteria

- [x] A reload followed by a jump in the same catch-up shows the target
      as the jump alone would, for wrapped and unwrapped text, by
      `user.follow`'s path and by commands.
- [x] A reload with the cursor on a last line of 16 MiB stays within the
      bound of `long_line_budget.rs`, in a budget test of its own.
- [x] The tests of reload-keeps-screen and reload-place-while-formatting
      pass unedited.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-19)

* **A jump is told from a reload by the session**, not by comparing
  places: `Open` (`crates/pathlamp-core/src/commands/open.rs`) keeps the
  generation of the last move of the location that was no document
  replaced in place. `move_to` and `make_current` set it; `reload`,
  `replace_derived` and `replace_directory` go through the new
  `re_place`, which does not. The view reads it as the hidden
  `Session::moved_generation`, which is not part of the command API, and
  `follow` (`crates/pathlamp-tui/src/view.rs`) holds the old place only
  when there was no move since it last caught up.
* **What ends where, in one catch-up:**
  * one or more reloads and a jump (`nav.goto`, `nav.back`,
    `nav.forward`, `nav.jump`, `mark.jump`, a search), in any order: as
    the jump alone, also to the line the cursor was on. The jump ends
    the cursor mode as it does alone; `search.next` keeps it, and the
    screen too when the match is on it (the screen is shown in the new
    text first, then the search);
  * a motion of the view (`view.goto`, `view.cursor`, `view.scroll`,
    `view.hscroll`) before or after the reload: it was made in the text
    still shown and the session has not heard of it. It was lost, before
    reload-keeps-screen too. Now the view finds its own cursor again in
    the new text and reports it. Its line numbers are the old text's:
    with lines inserted above, `view.goto` 20 after `doc.reload` is the
    text that was line 20, as the command answered. A directory listed
    again and the help made again (also by a resize) keep the line the
    session gives;
  * reloads alone hold the place, and a reload of a document that is
    not shown leaves the view as it is, as before.
* **While a formatting job is pending** a jump, `view.goto` to a line, a
  percent, the top or the bottom, and `view.cursor` end the held place,
  also when they go to where the view stands already.
* **The cost.** `show_held` asks `DocView::row_of_line`
  (`crates/pathlamp-tui/src/window.rs`) for the held row: it measures down
  to that row and looks whether the line still goes on there; only a
  line that ended above it is looked up by its end, which is then
  measured already. So a reload costs what reading and opening the text
  does, plus the height pass from the top of the document down to the
  cursor's row and the screen. It does not depend on how much of the
  line, or of the document, is below. Far down a line the rows above
  are measured, as for every place far down a document, for the row
  numbers are counted from the top.

  `doc.reload`, 16 MiB last line, in ms, before and after:

  | | release | debug |
  |---|---|---|
  | ASCII, cursor at its start | 1320, 31 | 8500, 120 |
  | not ASCII, cursor at its start | 3304, 44 | not measured, 164 |
  | ASCII, the middle (row 84 002) | not measured, 42 | not measured, 170 |
  | ASCII, the last row (167 936) | not measured, 40 | not measured, 163 |

  (8500 is the review's figure; the others were measured here.)
* **Found on the way and fixed**, as it came with reload-keeps-screen: in
  markdown, a reload with the cursor on a later line of the last
  paragraph (a search match, say) went to the top of the document, for
  no row starts on or after that line.
* Tests of this step: `crates/pathlamp-tui/tests/reload_then_move.rs`,
  `crates/pathlamp-tui/src/window_tests/reload.rs` (pieces measured and
  laid out), and two in `open.rs`.

### Left alone, not in this story

* `doc.close` and `doc.open` of a file that changed, in one request,
  show the old text: path and revision are the same, so the view keeps
  its layout.
* `view.goto target=bottom` on a long wrapped last line puts the top at
  its end and the cursor on its first row, off the screen; a reload then
  goes to the cursor.
* From the code: a reload while a search is typed in the cursor mode
  leaves the row to come back to (`Moves::row`,
  `crates/pathlamp-tui/src/search_mode.rs`) counted in the old text.

## Verified (2026-12-19)

Orchestrator: `xtask red`: 8 of 8 red commits red; `ci --affected`
passed; the review's own examples run on the branch: the followed change
is the first row (4 of 4), a 16 MB last line reloads in 30 ms (release).
Merged and ticked. What was left alone is filed: reload-then-command and
goto-bottom-long-last-line.
