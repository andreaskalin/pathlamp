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

## Adjusted (2026-12-31, against the code)

* **Read.** The layout's `FrozenRegion.header_lines` (`crates/pathlamp-layout/src/lib.rs:226`) is there only for a table that scrolls sideways. The header of any table is instead found by its lines (`Line.row == Some(0)`, the rule under it too).
* In a large table the header can be in a piece that is not laid out now; `DocView::aside` lays out such a piece beside the window.
* **Why it is larger than 3 points:** the header covers rows of the document, and how many depends on where the top is. Everything that counts rows must know it: `doc_rows` and `active_rows` (view.rs:1968, 1976), `effective_margin` 1986, `settle_at` and `reveal_at` (window.rs:1539, 1516), paging, where a search lands (`far_hit.rs`), clicks (`mouse.rs`), and painting of matches, selection and column cursor (`search_marks.rs:180`).
* **Depends on core 7** more than any other: view-works-out-its-rows puts "which rows are seen from this top" in one function. Before that, this would be one more special case in ten places.

**Settled here, as `less --header`:** an option, `view.table_header`, off by default (P123); switched for a session with `config.toggle name=view.table_header`, no key. The cursor cannot stand on the header that is kept. A header taller than a third of the screen is not kept.

**Part 1, the header is drawn and no row is hidden (5 points):**

- [ ] With the option on, a table whose header is above the top has its header and the rule on the first rows, until its last row leaves.
- [ ] Without it nothing changes.
- [ ] Property: paging down and up shows each row at least once; after a search, `n`, a jump to a line or a mark, the cursor's row is not under the header.
- [ ] A header taller than a third of the screen is not kept; nor is one in the record view.
- [ ] A table of many pieces costs no more a frame than without the option.

**Part 2, the header behaves like the table (3 points):**

- [ ] Scrolled sideways, the header moves with its columns, and the first column stays.
- [ ] A click on it does nothing; a drag that starts below it selects what is seen.
- [ ] Matches in the header are marked. A table in a list or a quote keeps its header too.

* **Crates:** pathlamp-tui, config. **Split roles:** yes for both (rows and source mapping). **Model:** opus (cross-cutting).
