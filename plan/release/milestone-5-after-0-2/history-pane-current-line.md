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

- [ ] The current row says the cursor's line after motions, a search and a click, in a file and in a
      list, with the pane opened before or after them.
- [ ] Back and forward go to the same places as before.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet, both.
