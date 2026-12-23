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

- [x] `view.format` that changes nothing moves neither cursor nor top.
- [x] After `search.start` and `search.abort` without a prompt the view is
      as before, and agrees with the session on the line.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

Tests: `crates/pathlamp-tui/tests/format_abort_place.rs`. No existing
test was changed.

### Today

* `view.format` that changes nothing lays out again: the top moves to a
  source line's first row, and the sideways scroll goes to 0. Also while
  the plan is being made, for a text that is not valid and for a line
  too long.
* A document that is not data is error 1002 and keeps the place (guard).
* `search.start` then `search.abort` moves the cursor or the top, with
  the cursor mode on and off; also after `search.next`, `search.prev`,
  `search.update` or a second `search.start`.

### Open

* The tests with the cursor mode off are by command only. With a prompt
  and the mode off Escape moves the cursor today:
  search-place-mode-off, not pinned here. The keys' guard is with the
  mode on.

## Settled by the orchestrator (2026-12-23)

* `search.start` and `search.abort` by command, with the cursor mode off, are
  this story's. The prompt with the mode off is search-place-mode-off.

## As built (2026-12-23)

* The session numbers the searches and says which one put the location back
  where it began (`Session::search_number`, `Session::search_returned`,
  hidden, no commands). So a jump to that very place is a jump, and a match
  there costs no reading of the matches; both were found by the review
  before the merge. The oracle of the window tests uses the same.

**Verified (orchestrator, 2026-12-23):** done together with its neighbour
(heading-step-at-last-line and format-and-abort-place, one branch): `xtask
red` 3 of 3; full `xtask ci` passed. The implementer left the acceptance tests
unchanged; the orchestrator corrected one that asked a step to pass by a real
heading. An opus review found two defects in the search part (a jump taken for
the end of the search, and all matches read as JSON on the main loop), fixed
with red tests first; its cases and 205 random sequences were run again: every
difference from `main` is one the stories ask for.
