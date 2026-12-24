# A resize that moves nothing, then a reload, does not scroll the search

As a reader in the cursor mode
I want the screen to stay when the match I typed is on it
so that a file that changes does not move what I read.

## Refinement

* **Found 2026-12-21** by the second review of reload-while-typing: 18 of
  2112 resize cases. 80x24, a file with long lines, cursor 45:75 after a
  scroll of -3, `/gamma d`, a resize to 100x24, a reload that changes a line
  on the screen: line 45, top row 58 becomes line 42, top row 35. The cursor
  goes to the match either way when Enter is pressed. Not on `main` before
  that story.
* Likely cause, from the code: `Typed::moved` is set only when the row number
  of the top or of the cursor changes, so the line is typed once more after
  a taller screen or a new width that leaves those numbers alone.
* Seen once in the same runs, one-line JSON after several reloads: Escape
  leaves the view at 2:2596 and the session at 2:121. Look at it here.

## Acceptance criteria

- [ ] After any resize while a search is typed, a reload leaves the screen
      where it is when the match is the same and on the screen.
- [ ] The view and the session are at the same place after Escape in the
      JSON case, or the story says why not.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 4 (2 before the place in a changed long line). **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

Tests: `typed_place_after_resize.rs` (7, all red on b21dfd69) and
`typed_place_after_resize_guards.rs` (8, green), in
`crates/pathlamp-tui/tests/`. No existing test was changed.

* The fault is still there. It shows after a lower screen (cursor mode on
  and off) and after a much taller one: a reload that changes a line between
  the search's start and its match moves the screen or the cursor, although
  the match was on it. On the story's screen 80x20, and 80x12 and back, move
  the column from 75 to 43. Wider, narrower and taller there do not fail.
* The story's own numbers (line 42, top row 35) come from another thing: a
  reload that changes line 42, then one that changes line 45. The line the
  search began on is then changed, its start goes to the line's first
  character, and `gamma d` is found on line 42: another match. It happens
  without any resize, so it is not pinned.
* Without a resize, the same reload moves the column from 75 to 43 too (the
  line typed once more, "as built" in reload-while-typing). Not pinned
  either way. After a resize and back the criterion asks for the screen
  typing left.
* The JSON case is there: view 2:1465, session 2:121, after a reload that
  changes the one line and adds an empty one above. **It is the same with no
  search prompt at all** (the same reload of the same viewer), so the search
  is not the cause. The test asks for one place after Escape, as the
  criterion does; the story may instead say why not, and then the
  orchestrator takes that test out.

## Settled by the orchestrator (2026-12-24)

* One rule, resized or not: after a reload that leaves the match typed the
  same and on the screen, nothing moves, the column cursor included. If a test
  of reload-while-typing pins the column of a line typed again, say so.
* The JSON case needs no search: a reload of one-line JSON in the cursor mode
  leaves the view and the session apart, so `g d` looks up another word. It is
  corrected here, search or not.

## Implementer's notes (2026-12-24)

* **Stopped on a conflict; not finished.** The rule settled above and an older
  test ask for opposite things:
  `a_search_goes_on_from_where_its_changed_line_is_found`
  (`reload_while_typing_cases.rs`). There `zebra` has scrolled the start of the
  search away, and the reload changes or removes the line the search began at.
  The match is the same and on the screen. The rule keeps the cursor in column
  8; the test wants column 1, that of the line typed once more. The screen's
  top is the same in both. 3 of its 16 cases differ. The test is not changed
  and fails; it is the only one of 2636 in pathlamp-tui.
* **Cause:** as supposed, and also without a resize: after any change between
  the start of the search and its match the line was typed once more, unless a
  row number had moved (`Typed::moved`).
* **Now** (`over_reload` in `search_mode.rs`): a match that was on the screen
  and is found again at the same text holds the place. If the reload takes it
  off the screen, the line is typed once more. `Typed::moved` is still needed
  for a view that a new layout moved when there is no match, or another one.
* **The JSON case** had the cause of reload-character-above-top and is
  corrected by it, search or not: view and session are both at 2:121. That is
  far from the character left (1547): in a changed line the session finds a
  place no further in than the line's first 120 bytes
  (`pathlamp-nav`, `anchor.rs`).
* Test of this step: `typed_place_no_resize.rs`.
* **Not done:** the comparison with `main` over random sequences, and the
  window properties at ten times their cases.
* The rule stands where the line the search began on has changed: three cases
  of `a_search_goes_on_from_where_its_changed_line_is_found`
  (reload-while-typing) now expect the cursor where it was. The orchestrator
  changed them.
* **A place in a changed long line:** `re_anchor` in `crates/pathlamp-nav`
  finds it no further in than the first 120 bytes, so in one-line JSON the
  session goes to column 121, and with it, since this story, the view. In the
  same line, changed, the place is found by what the line has in common with
  the old one from its start and from its end: a place in the part before the
  change stays, one after it moves with the end, one inside it goes to the
  start of the change. For every user of `re_anchor`: marks, the history, `n`.
