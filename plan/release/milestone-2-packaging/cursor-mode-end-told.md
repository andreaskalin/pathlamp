# The end of the cursor mode is told in time, and leaves no blank row

As a script author
I want the same commands to give the same answer every time
so that I can trust them, and the project its tests.

## Refinement

* **Found 2026-12-24** by the implementer of back-keeps-cursor-entry; both
  older, the same at the branch point.
* **By chance:** `view.cursor` with a column and then `pane.open` in one
  request leaves the end of the cursor mode untold until the next turn of the
  loop. Back then has the column or not, both answers in 150 repeats. The rule
  of `docs/command-api.md` (commands of one request behave as sent one at a
  time) does not hold there, and `several_in_one_request_property` can fail
  now and then: it did once.
* **Blank last row:** after a search and `view.wrap` off in one very long line
  (several pieces), `view.column` can leave the last row of the screen blank:
  width 20, height 10, `[search, wrap off, column on]`.
  `a_window_answers_as_the_whole_view_wrapped_and_not` found it at 640 cases.

## Acceptance criteria

- [x] The end of the cursor mode, however it comes (a pane takes the focus, a
      prompt, a jump), is known to the session before the next command, in one
      request and in several: 200 repeats give one answer.
- [x] After `view.column` every row of the screen shows text while there is
      text; the window property holds at 640 cases, its seed kept.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  back-keeps-cursor-entry. The first part soon: it can fail the full suite.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* **Tests** (`crates/pathlamp-tui/tests/`): `cursor_mode_end_told.rs` and
  `column_keeps_rows.rs` (red), `cursor_mode_end_told_guards.rs` (pass
  today).
* **Cause, the end of the mode:** `catch_up` in `front_end.rs` runs
  `tell_place` before `column::leave_unfocused`, and nothing tells the
  session after it. The next catch-up does, whenever it comes. Between two
  requests it comes by itself only if something else turns the loop (a job
  that ended, a watched file), so the answer varies by timing; with nothing
  in between, the session keeps the column, every time.
* **Ways told late:** a pane taking the focus (`pane.open`, `pane.focus`;
  not `dir`, which is a jump) and every prompt but the search prompt
  (`command`, `files`, `headings`, `project`). Told in time already:
  `view.column` off and the jumps.
* **What is told:** the start of the line, as after `view.column` off and as
  a later turn tells today.
* **Instead of 200 repeats:** the next command is asked with nothing that
  can turn the loop between (one batch; separate requests only for prompts).
* A prototype (`tell_place` again after `leave_unfocused`) turns
  `cursor_mode_end_told.rs` green.
* **Blank row:** wrap off only (numbered or not); wrapped passes today. Seen
  with the story's text: after `view.column` the column begins on the search
  mark through `place_column`, and the last row is empty. Likely the window
  is slid there and not made to hold the screen again; not confirmed. The
  proptest seed is left to the fix.
* No existing test was changed.

## Settled by the orchestrator (2026-12-24)

* The test writer's readings hold: Escape gives back the place from before the
  prompt, also when a script moved the session meanwhile; the end of the
  cursor mode tells the start of the line, as `view.column` off does; the mode
  stays off after Escape from `:`; `project`, `find` and `filter` hold no
  place.

## Implementer's notes (2026-12-24)

* **The end of the mode:** `catch_up` leaves the mode before it tells the
  place, not after. Nothing else was needed.
* **The blank row:** as the test writer guessed. `place_column` slides the
  window to the start of the line, and in a line of several pieces that is away
  from the screen; `view.column` did not put the top back. It does now, as
  `view.cursor` did already. The top itself could be lost too.
* **The same in `sel.start`** after a selection made with the mouse (another
  top): corrected, `column_keeps_rows_ways.rs`. A reload in the mode is right.
* The seed is kept in `proptest-regressions/window_tests/property.txt`, its
  comment cut (it was 246 KB). The frozen oracle is unchanged: its searches have
  one match in a line, so the new rule for `v` gives the same there.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 3 of 3; full
`xtask ci` passed on the branch with `main` merged in. The opus review before
the merge found three things, corrected red tests first: a prompt opened over a
search after a script had left the document searched, a record view that the
search had closed, and `v` on a match that begins above the screen. The
corrections were read by the orchestrator, with one guard added (Escape after a
search in the record view, no script); they had no second opus review.
