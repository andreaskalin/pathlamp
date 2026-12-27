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

* **Settled after the tests, 2026-12-27:**
  * The last criterion was "at most 4 times that of 8 columns". It holds today (1.0 to 1.7 in a debug build), and it gets worse
    by a good mend, since narrow tables gain more. So it is a guard, and the story is judged by the times above.
    Today: 61, 41 and 38 ms with 100 columns, 98, 70 and 61 with 250.
  * The bound in bytes is that of chopped lines, `REACH`, for all tables. A line down must not place the window anew at each
    press where a screen of rows is longer than that.
  * One motion places the window once, also when the view is scrolled sideways (twice today).

## Acceptance criteria

- [ ] A cell of one plain span is laid out without a builder of its own; lines and map are the same
      (property).
- [ ] To lay a plain table out makes at most 10 allocations for a cell.
- [ ] The window holds the screen and at most a fixed number of source bytes to each side, also with many
      columns.
- [ ] In a release build, a table of 5,000 records: going to a line, a page down and `G` take at most 20 ms with 250 columns
      and 15 with 100, and a line down stays at 2 (measured, not a test).
- [ ] In a debug build a window of 250 columns takes at most 4 times one of 8 with rows as long (a guard, see below).

## Execution notes

* **Crates:** pathlamp-layout, `window.rs` in pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
