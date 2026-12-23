# With the cursor mode off, a search begins and ends without moving the screen

As a reader without the cursor mode
I want opening and cancelling a search to leave the screen alone
so that I am where I was.

## Refinement

* **Found 2026-12-20** by search-return-place and its review; older, the
  same on `main` (dc744a81). With the cursor mode on it is fixed there.
* When the screen begins in the middle of a wrapped line, opening the
  prompt puts the top on that line's first row: top 59 to 56, the cursor
  from row 66 to 65, while the session stays on line 34. Escape does not
  bring it back. In another case the view was on line 51 and the session
  on 53.
* Beside it, with the cursor mode on or off: in the directory pane, hidden
  files shown while a search is typed, then Escape: the cursor goes back to
  line 11, which is another file by then.

* From the test writer of reload-while-typing: with the mode off, a reload
  that removes the match, or adds a nearer one, while a search is typed
  leaves the view at the old match (line 41, top 38). A viewer that had the
  new text from the start goes back to where the search began, or to the
  nearer match. Enter after a removed match differs in the same way.
* From the review of format-and-abort-place (2026-12-23), older: a search
  begun by command and left running, cursor mode off: `search.start` at line
  40, read on to line 90, then `/` and Escape: the view is at line 40, and
  `/z` Enter searches from line 40. The prompt has to begin a search of its
  own at the place shown. With the mode on it is right.
* Also there, older, scripts only: after another document was shown,
  `search.abort` puts the top one row off, in one-line JSON at row 0 instead
  of 20, where `docs/commands.md` says "exactly".

## Acceptance criteria

- [ ] With the cursor mode off, opening a search prompt moves neither top
      nor cursor, and Escape with no new layout gives the same screen; the
      view and the session are on the same line.
- [ ] After a new layout while typing, Escape goes to the text the search
      began at, as with the mode on.
- [ ] A reload that removes the match, or adds a nearer one, while a search
      is typed shows what typing it in the new text shows.
- [ ] `/` after a search by command was left running begins at the place
      shown, and Escape goes back there.
- [ ] In the directory pane Escape goes back to the entry the search began
      at when the listing has changed.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place: use its origin (`search_mode.rs`, `held.rs`).
* **Points:** 5 (3 before the directory pane and the search left running). **Model:** sonnet (writer), opus (implementer).
