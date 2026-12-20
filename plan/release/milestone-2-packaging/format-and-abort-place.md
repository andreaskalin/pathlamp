# Formatting what is formatted, and cancelling a search by command, keep the place

As a reader in the cursor mode
I want a command that changes nothing to leave my place alone
so that the screen does not move for no reason.

## Refinement

* **Found 2026-12-20** by the review of search-return-place; both older,
  reproduced on `main` (2f68da26).
* `view.format` with `enabled: true` on JSON that is formatted already
  scrolls the cursor's row to the top of the screen (top 1 becomes 10).
* `search.start` and then `search.abort`, with no prompt open, leave the
  cursor on another row: 15, while the session is on line 10. A script
  does this; the keys always open the prompt.

## Acceptance criteria

- [ ] `view.format` that changes nothing moves neither cursor nor top.
- [ ] After `search.start` and `search.abort` without a prompt the view is
      as before, and agrees with the session on the line.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
