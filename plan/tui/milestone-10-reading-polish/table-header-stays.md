# The header of a long table can stay on the screen

As a reader of a table longer than the screen
I want an option that keeps the names of the columns in view
so that I know what a number far down stands for.

## Refinement

* **P123**, 2026-12-26: an option, off by default, as `less --header`. Found by the design study of
  large-tables-open (release 5): scrolling down takes the header away today, though
  `docs/architecture.md` spoke of a frozen header. `FrozenRegion::header_lines` in pathlamp-layout is used
  by nobody.
* The first column is frozen already when a table is scrolled sideways; both together leave the corner.
* **To settle when it is adjusted:** the name of the option and whether a command switches it while one
  reads; a header that wraps over several rows, and a screen too low for it; a table inside a list or a
  quote; what a click on the header does; that the rows under it count for "where the screen begins"
  (`top`, search, `ctrl-f`), so that no row is hidden by it.

## Acceptance criteria

- [ ] With the option on, the header of the table at the top of the screen is shown there for as long as
      rows of that table follow, for CSV files and markdown tables, also scrolled sideways.
- [ ] Without it nothing changes.
- [ ] No row is skipped or hidden by paging, by a search or by going to a line (property).

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-layout. **Split roles** (P100). After release 5's large tables
  (table-measured-without-layout to wide-cell-beside-many-columns).
* **Points:** 3. **Model:** opus.
