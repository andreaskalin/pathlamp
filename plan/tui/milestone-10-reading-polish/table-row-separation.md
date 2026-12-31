# Rows of a wrapped table can be told apart

As a reader
I want to see where each row of a table starts when its cells wrap
so that I do not read two rows as one.

## Refinement

* Found on the tui 6 demo (2026-10-10): when a table is shrunk and
  its cells wrap, nothing marks where a row begins. markless avoids
  the problem by never wrapping (it clips).
* Andreas on a rule between rows: it "would consume an entire row. A
  bit wasteful perhaps? Hard to tell without seeing it though."
* Candidates, cheapest in rows first:
  1. A mark in the table's left border on the first line of each row
     (`├` in Unicode, `+` in ASCII); costs no rows.
  2. The continuation lines of a row drawn dim; costs no rows, needs
     the `dim` attribute and falls away where it is missing.
  3. A rule between rows, only in a table where at least one row
     wraps; costs one line per row.
* **Build 1 and 3 behind an option and let Andreas choose the
  default by looking**: `view.table_rows = "mark" | "rule" | "none"`.
  A new option is not a contract change (`docs/configuration.md`).
* Rules and marks are drawn by `pathlamp-layout` and map to no
  source position, like a frame.

## Acceptance criteria

- [ ] With `view.table_rows = "mark"`, every row's first line has the
      mark in the left border and its other lines do not; the table
      takes as many lines as with `"none"`.
- [ ] With `"rule"`, a table with at least one wrapped row has a rule
      between rows; a table where no row wraps has none.
- [ ] Marks and rules map to no source position; the property
      `anything_lays_out_validly` still passes.
- [ ] The ASCII glyph set draws both.
- [ ] `config.set` changes it in a running viewer; the default is
      recorded in `docs/configuration.md` once Andreas has chosen.

## Execution notes

* **Crates:** pathlamp-layout (table.rs), pathlamp-core (the option),
  pathlamp-tui.
* **Commands:** none new; `config.set`, `config.toggle`.
* **Depends on:** markdown/milestone-3 tables.
* **Model:** sonnet (touches layout's source mapping: split roles).

## Adjusted (2026-12-31, against the code)

* **Stale:** the first proposal, a mark in the table's left border (`├`). A table has no left border now: one blank, the cells, and `│` between columns. **Seen** at 70 columns.
* **Read.** `lay_out_row` (`crates/pathlamp-layout/src/table.rs:729`) draws each line `k` of a row and puts `g.bar` between the cells (also in `empty_cells`, for many empty ones). `glyph` (l. 254) has the characters.
* **Three ways** (A is what the program drew; B and C are drawn by hand):

  ```
  A, today                         B, dashed bar on further lines    C, rule between rows
   alpha │ opens the file and       alpha │ opens the file and       alpha │ opens the file and
         │ reads the whole of it          ┊ reads the whole of it          │ reads the whole of it
   beta  │ closes it                beta  │ closes it               ───────┼───────────────────────
   gamma │ sends the selection      gamma │ sends the selection      beta  │ closes it
         │ to another pane                ┊ to another pane         ───────┼───────────────────────
                                                                     gamma │ sends the selection
  ```

* **B is the default proposed.** It costs no row, only the drawn character changes, and `┊` is as wide as `│` and also three bytes, so the measures (`JOINED_CELL`, l. 295) hold. In ASCII: `|` and `:`. Its limit: a table of one column has no bar, so nothing changes there.
* **C** adds rows: the height pass (`Plan::height` 596, `has_tall_row` 576), the pieces of a large table, stepping by row (`row_step` in `record.rs`, `row_steps_on` in `window.rs:797`) and what a new row says of the source. That is 5 points with split roles.

Acceptance criteria (replace; for B):

- [ ] In a row of several lines the bars of the first line are `│`, those of the further ones `┊`; with ASCII glyphs `|` and `:`.
- [ ] A table where no row wraps is drawn as before.
- [ ] The number of lines, their widths and the map to the source are the same as before (property test against today's layout with the bars replaced).
- [ ] An option turns it off: `view.table_row_marks`, on by default.
- [ ] With joined empty cells (more than four side by side) the bars are dashed too.

* **Crates:** layout, config; a setter in pathlamp-tui (`follow_config`), merged when that crate is free. **Split roles:** no: the source map does not change, and a test proves it. **Points:** 3. **Model:** sonnet.
* The pinned layouts (tests `table_layouts_pinned` and `table_cells_pinned`) change on purpose; the reviewer looks at the diff.
