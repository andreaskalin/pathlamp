# A selection that a script made keeps its end when a key moves the cursor

As a script author
I want a selection I set to grow from its own end
so that a key does not bring back one that was there before.

## Refinement

* **Found 2026-12-31** by the second review of wheel-leaves-a-selection, seen in random runs of the virtual viewer; older.
* After `sel.set` or `sel.extend` by a script, which leaves the cursor elsewhere, a later motion that lands on the very character where the cursor stood
  gives the selection the free end it had before (`free` in `crates/pathlamp-tui/src/selection.rs`, `end != selection.parked`). Example: the cursor at offset 2386,
  the selection 5289 to 5376.
* No key does it alone, so few will meet it.

## Acceptance criteria

- [ ] `sel.set`, then motions of which one ends where the cursor was: the free end is where the last motion went.

## Execution notes

* **Crates:** pathlamp-tui. One implementer, test-first.
* **Points:** 1. **Model:** sonnet.
