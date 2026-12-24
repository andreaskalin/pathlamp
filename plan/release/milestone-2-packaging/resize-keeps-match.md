# After a resize the session is still on the match

As a reader who resizes the terminal after a search
I want `n` and `N` to go on from the match
so that none is skipped or repeated.

## Refinement

* **Found 2026-12-24** by the review of search-repeats-as-less, on `main` before
  it too: after a resize of the terminal the session's cursor sometimes moves
  from the match to the start of its line, and `n` or `N` starts from there.
  About 2,200 of 16,100 random runs on a loaded machine: it depends on timing.
* The cause is not known. Find it first (superpowers:systematic-debugging).

## Acceptance criteria

- [ ] The cause is named here, and a test that does not depend on timing is red
      before the correction.
- [ ] After a resize the session's offset is that of the match, with the cursor
      mode on and off.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** opus.
