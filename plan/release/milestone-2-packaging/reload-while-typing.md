# A reload while a search is typed leaves the cursor where typing left it

As a reader in the cursor mode
I want a file that changes while I type a search not to move the cursor
so that the screen does not jump under what I am typing.

## Refinement

* **Found 2026-12-20** by a test of search-return-place that failed now
  and then; older than that story (the same on `main`, 2f68da26).
* While a search is typed the column cursor stays where it is, or on the
  nearest row of the screen when the match scrolled it away. A reload then
  puts it on the match, as if the search had been accepted, also when the
  text read is the same. Seen: `zebra` typed, cursor (36, 8); after
  `doc.reload` of the same text, or the watcher's reload, (41, 1), the
  match. Escape goes back to the right place since search-return-place.
* Not looked at: whether the top moves too, and what the next typed
  character and Enter do after it.

## Acceptance criteria

- [ ] While a search is typed, a reload of the same text, and one that
      adds lines above, leaves the cursor on the text and the row of the
      screen where typing left it, and the match highlighted.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
