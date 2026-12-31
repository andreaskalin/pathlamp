# Tall formulas and extreme widths cost in proportion

As a reader of files that others wrote
I want strange drawings and widths to cost little
so that nothing I open or ask for ends the program.

## Refinement

* **Found 2026-12-31** by the same review, seen, low:
  * thousands of formulas that are only a high rule (`$$\rule{1em}{200em}$$`): `G` costs 1 s of processor time for 180 kB, 4 s for 1.3 MB; likely the layout of the 200 rows of each;
  * `pathlamp render --width 65535`: 3,000 tiny diagrams (150 kB) pass 4 GB; a CSV of 280 kB with one wide cell takes 2.6 GB.
* For the width: a lower highest width, or the rows written without their blanks.

## Acceptance criteria

- [ ] `G` in 1 MB of such formulas takes some frames at most.
- [ ] Both files at the highest width allowed stay under 500 MB.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-core, pathlamp
* **Depends on:** nothing
* **Points:** 2. **Model:** sonnet
