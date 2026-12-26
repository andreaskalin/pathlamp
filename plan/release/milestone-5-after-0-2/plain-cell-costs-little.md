# A table of some hundred columns is drawn within a frame

As a reader of data files
I want a table with 250 columns to scroll as well as one with eight
so that a wide export is as easy to read as a narrow one.

## Refinement

* Split from [large-tables-open](large-tables-open.md) on 2026-12-26: the fourth of five. After it a window
  of 240 rows with 250 columns is 60,000 cells, some 0.2 s at what a cell costs today (an estimate).
* Each cell gets a `Builder` of its own with cloned options, is copied twice (`Row::cell`), and is drawn as
  four runs, each with a `String` for its text and one for its class
  (`crates/pathlamp-layout/src/table.rs`).

## Acceptance criteria

- [ ] A cell of one plain span is laid out without a builder of its own; lines and map are the same
      (property).
- [ ] To lay a plain table out makes at most 10 allocations for a cell.
- [ ] The window holds the screen and at most a fixed number of source bytes to each side, also with many
      columns.
- [ ] To draw a window of a table of 250 columns takes at most 4 times that of one of 8 columns with the
      same bytes on the screen (budget test).

## Execution notes

* **Crates:** pathlamp-layout, `window.rs` in pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
