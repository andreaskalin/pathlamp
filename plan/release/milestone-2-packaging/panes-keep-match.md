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

- [ ] In both cases the session's offset is the match's, before and after, and `n`
      and `N` go on from it.
- [ ] Every other way to give a pane the focus and take it back does the same.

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
