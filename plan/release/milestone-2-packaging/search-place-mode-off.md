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

## Acceptance criteria

- [ ] With the cursor mode off, opening a search prompt moves neither top
      nor cursor, and Escape with no new layout gives the same screen; the
      view and the session are on the same line.
- [ ] After a new layout while typing, Escape goes to the text the search
      began at, as with the mode on.
- [ ] In the directory pane Escape goes back to the entry the search began
      at when the listing has changed.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place: use its origin (`search_mode.rs`, `held.rs`).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
