# The match stays when the focus comes back from a pane

As a reader who looks at the directory or the outline after a search
I want to be on the match when I come back
so that `n` goes on from it.

## Refinement

* **Found 2026-12-24** by the implementer of resize-keeps-match, older:
  * Cursor mode off: moving the focus from the directory pane back to the
    document puts the session at the start of the line (`dir_pane::leave` uses
    `nav.goto` with a line).
  * Cursor mode on: opening the outline does the same; from the code, because the
    focus leaves the document and the mode ends.

## Acceptance criteria

- [x] In both cases the session's offset is the match's, before and after, and `n`
      and `N` go on from it.
- [x] Every other way to give a pane the focus and take it back does the same.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* **Tests** (`crates/pathlamp-tui/tests/`): `panes_keep_match.rs` (13 red),
  `panes_keep_match_guards.rs` (10, pass today), shared
  `panes_match_common/`.
* **Fails today, cursor mode off:** only the directory pane, every way back
  but `nav.back`, also after a resize or a reload meanwhile.
* **Fails today, cursor mode on:** every pane and every way back but
  `nav.back`; with the contents, the history and the results pane the session
  has the start of the line already while the pane has the focus.
* **The mode ends** when a pane takes the focus (`column.rs`, module
  documentation; `cursor_mode_end_told.rs`). The tests ask only about the
  session's place; a guard has the mode ended.
* **To decide:** `cursor_mode_end_told.rs` and its guard of
  `view.column enabled=false` settle that the end of the mode tells the start
  of the line, with a column that is no search match. So the red tests are
  about a searched match only. Keeping any place in the line (a cursor moved
  with `w`) would contradict those tests; no test here asks for it. Not looked
  at by a test: what `view.column enabled=false` and a prompt other than
  search should tell on a match.
* **A heading chosen in the contents** is a motion (`view.goto`), not a jump
  of the history: `nav.back` does not come back from it to the match.
* No existing test was changed. The whole of pathlamp-tui ran: 2755 passed,
  the 13 red tests failed.

## Settled by the orchestrator (2026-12-24)

* **One rule: the session's place in its line holds until the cursor leaves the
  line**, whatever it came from (a match, `w`, a script). resize-keeps-match has
  it for the cursor mode off. The end of the cursor mode follows it too, by a
  pane, a prompt or `view.column enabled=false`: the session stays on the
  character. cursor-mode-end-told had said "the start of the line"; its point was
  one answer every time, and that stays. Its tests are changed so by the
  orchestrator.
* The cursor mode still ends when a pane takes the focus.
* A heading chosen in the contents is a motion, not a jump: `nav.back` is as
  today.

## Implementer's notes (2026-12-24)

* **One rule**, `Position::same_place` in `place.rs`: while the view has no
  character to tell, the session's place holds as long as the cursor is on the
  line. The end of the cursor mode is no motion, so nothing is done for a pane,
  a prompt, a copy or `view.column enabled=false` by itself.
* **The mode ends in one way**, `DocView::end_column` (`held.rs`): the view stays
  on the text the mode was on. That also holds for joined lines and for a row
  that draws no text (a table's divider), where view and session were on
  different lines.
* **The directory pane** goes back to the place in the history entry that was
  left (`away.rs`), which the session has found again after a reload, and asks
  the same rule whether the area is still on it.
* **Found on the way**, each with a red test in `tests/place_in_line.rs`: Escape
  from a search when a script turned the mode off meanwhile; a place told by a
  script before the directory pane; a character that the narrower text beside
  the pane does not draw; the status line that spoke of the start of the line.
* **Left as they are**, all older:
  * With the mode on, a new layout may tell its character again: another one
    when the row now breaks at the space it was on, and the mode's own when a
    script had told another. When it is told depends on what turns the loop
    after a resize.
  * The mode turned on in a prompt, then Escape, on a row of joined lines: the
    view and the session may be on different lines.
  * A script's place on a table's divider in the mode is lost when it ends.

## Review before the merge (2026-12-24): to correct, red tests first

An opus review ran some 80,000 random sequences on both trees: nothing that must
stop the merge. To correct here:

1. **The way back from the directory pane uses an old offset** when the file was
   closed and changed on disk meanwhile (a script and an edit): refused with
   "invalid position", or another line. The history entry of a closed file is
   brought into the new text only when it is opened again (`way_back` in
   `away.rs`). The offset is for a file that is still open in the edition known;
   else the line, as before.
2. **After a copy** (`sel.yank`, which ends the mode) the place is the start of the
   selection, as in vim after `y`; it is the end now.

**Left:** a script in a directory listing that ends the mode after `doc.close` can
leave view and session on different lines (it did before `doc.close` too); a
script that starts a search under an open `:` prompt, until the prompt closes.

**Settled (orchestrator):** vim 9.1, run by the reviewer: after `y` the cursor is
at the start of the selection, and the screen shows it; `V` upward keeps its
column, and so does pathlamp: a copy made with the free end at the start moves
nothing. Where the start lands on the screen is as for a jump. After a file that
was closed and changed, only the line is promised. A mouse selection outside the
cursor mode moves nothing when it is copied, as today.

## Implementer's notes, after the review (2026-12-24)

* **The way back from the directory pane** is by the line, and then by the
  column if the line has it, never by an offset: a closed file is opened by the
  way back itself, so nothing is known of its text before. For a file that is
  open, line and column are the same place as the offset.
* **A way back that is refused** left the session on the directory and the view
  on the old text (older). A file with fewer lines is now come back to on its
  last line, where `nav.back` has it. A file that is gone leaves the reader in
  the directory: the pane has the focus again, or the document area shows the
  directory when the pane was closed; the error is returned as before. The place
  left stays known, for when the file is there again
  (`tests/dir_pane_refused.rs`).
* **A copy** moves the column cursor to the start of the selection and tells the
  session before the mode ends (`ViewState::go_to_selection_start`). Nothing moves
  when the cursor is the free end and that is not after the anchor. On the
  screen the text stays; off it, the start is shown on the top row, as for a
  search. In the record view the start is a value's character.
* **Where the start draws nothing** (a heading's mark, a table's bar) the cursor
  is on the nearest character drawn, as `view.cursor` has it.
* **Left, older:** a file whose last line is blank has no row for it, so the
  session is on that line and the view on the first; `nav.back` and `nav.goto`
  do the same.
* **The frozen oracle** of the window tests (`src/window_tests/oracle/`) has the
  older meaning of the end of the mode and of a copy, so
  `cursor_and_selection_steps_land_where_the_whole_document_view_lands` fails now
  and then. Its header has changes of meaning made there too; left to the
  orchestrator.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 13 of 13 in two runs; full `xtask ci` passed; an opus review
before the merge, some 80,000 random sequences, its two findings corrected red
tests first. The orchestrator changed three older tests that had the old rule, and
the frozen view learned the new ones in a commit of its own. Left:
blank-last-line-after-reload.
