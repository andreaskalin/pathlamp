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
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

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
