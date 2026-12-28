# The history pane shows the line the reader is on

As a reader with the history pane open
I want the row of the current entry to say where I am
so that the numbers in it can be trusted.

## Refinement

* **Found 2026-12-26** by the second review of callers-list-fills-itself; older, seen on `main`. The
  current row shows the line stored when the entry was made: after `j`, `j` and `g h` it says `:1` with
  the cursor on line 3, and `:3` after a step back and forward. In a file too, not only in lists.
* The stored line is brought up to date when the entry is left. Settled: the current row shows the
  line of the cursor, in the pane and in what `nav.history` gives; the other rows as now.

## Acceptance criteria

- [x] The current row says the cursor's line after motions, a search and a click, in a file and in a
      list, with the pane opened before or after them.
- [x] Back and forward go to the same places as before.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet, both.

**Verified 2026-12-28:** 8 red tests proven (7 in `history_current_line.rs`, 1 in the core). `nav.history` gives the cursor's `pos` for the current entry, during a typed search too; its other parts and the other
entries stay as recorded. One older test, `update_does_not_push_history`, now expects the match's place. Review: 6,000 random walks on each side against `main` (284,000 steps), no other place, entry or count. **Accepted:** in a
filtered or collapsed directory a place brought there says the recorded line until the cursor moves, also after a letter is typed in a search (1 of 2,000 walks); only the number is wrong. Full `ci` of the three joined (a5b6af5a): passed, 13,648 tests.
