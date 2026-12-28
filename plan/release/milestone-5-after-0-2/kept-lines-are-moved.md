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
* **Settled 2026-12-28 (the contract):** `layout_pieces` takes `previous: Option<(Layout, Range<usize>)>`, by value, and moves what it keeps out of it: the lines, their
  units (`PositionMap` gives its lines up) and the tables and code blocks of a kept block. The one caller with a previous layout, `DocView::hold_around` in `window.rs`, replaces
  `self.layout` right after the call, so it takes it out (`mem::take`) and nothing sees the view between. The other callers give `None`.
* **To measure apart, seen while reading:** `PositionMap::new` sorts all entries of the window anew on every slide, kept lines too. If that is a large part of the
  12 ms, moving the lines alone does not reach the second criterion: tell the orchestrator the figures before more is built.
* **Measured 2026-12-28** (release build, a CSV of 3,000 rows, a window of 200x50, 400 steps down): a slide takes some 5 to 7 ms with 100 columns and 8 to 10 with 250; the copying of the kept lines is 55 to 62 % of it, before the old
  layout is dropped, and the position map 5 to 11 %. So the story goes on as settled, and the sorting of the position map is left alone. The second criterion is held against the time of a slide, best of several: the slowest single `j` is mostly noise.
* After room-in-a-line (markdown 6), which changes the same files.

## Acceptance criteria

- [x] When the window slides, a line that it keeps makes no allocation of its own (counted; the tables of the position map as a whole are not a line's).
- [x] A slide of the window in a table of 250 columns takes at most half the time it takes now (`layout_pieces` and the drop of the old layout; best of several, measured in a release build).

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui. **Split roles** (P100). After plain-cell-costs-little.
* **Points:** 2. **Model:** opus.

## Verified

Merged 2026-12-28 (1fb949497). Red proven: c6bd9e1a (10 tests). Release build, best slide with the drop of the old layout: 250 columns 2.7 ms and not 8.1 (33 %), 100 columns 2.7 and not 6.9 (40 %); the machine was loaded, so the medians (44 and 49 %) say less. What is left is the laying out of the new rows. Full `ci`: 13,976 passed, 0 failed.
