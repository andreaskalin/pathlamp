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

- [ ] The end of the cursor mode, however it comes (a pane takes the focus, a
      prompt, a jump), is known to the session before the next command, in one
      request and in several: 200 repeats give one answer.
- [ ] After `view.column` every row of the screen shows text while there is
      text; the window property holds at 640 cases, its seed kept.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  back-keeps-cursor-entry. The first part soon: it can fail the full suite.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
