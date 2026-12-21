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
