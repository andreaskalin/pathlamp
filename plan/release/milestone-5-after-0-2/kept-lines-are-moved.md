# The lines a window keeps are moved, not copied

As a reader of a table of some hundred columns
I want every line down to be equally quick
so that scrolling is even.

## Refinement

* **Found 2026-12-27** by plain-cell-costs-little. When the window slides, the lines that it keeps are cloned: `layout_pieces` takes the
  previous layout by reference. About every twentieth `j` slides the window and takes 12 ms with 100 columns and 16 with 250,
  the others 2. An estimate: half of that, or more, is the copying. Measure it first; close the story if it is not so.
* **Proposed:** `previous` is given by value and its lines are moved. That is a change of a public function of pathlamp-layout: the
  orchestrator settles it when the story is adjusted.
* Beside it, for whoever takes it up: the class of a run is a `String` of its own, 4 of some 8 allocations of a drawn cell.
  A shared string changes the contract of `Run`; not part of this.

## Acceptance criteria

- [ ] When the window slides, a line that it keeps makes no allocation (counted).
- [ ] The slowest `j` in a table of 250 columns takes at most half the time it takes now (measured in a release build).

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui. **Split roles** (P100). After plain-cell-costs-little.
* **Points:** 2. **Model:** opus.
