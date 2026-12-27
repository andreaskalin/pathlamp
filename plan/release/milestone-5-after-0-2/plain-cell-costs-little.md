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

- [x] A cell of one plain span is laid out without a builder of its own; lines and map are the same
      (property).
- [x] To lay a plain table out makes at most 10 allocations for a cell.
- [x] The window holds the screen and at most a fixed number of source bytes to each side, also with many
      columns.
- [x] In a release build, a table of 5,000 records: going to a line, a page down and `G` take at most 20 ms with 250 columns
      and 15 with 100, and a line down stays at 2 (measured, not a test).
- [x] In a debug build a window of 250 columns takes at most 4 times one of 8 with rows as long (a guard, see below).

## Execution notes

* **Crates:** pathlamp-layout, `window.rs` in pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** opus.

**As built:** a cell of one text as it is in the source is drawn from it (`cell::written`); every other goes through a builder as before. The window
of every document is bounded to 64 KiB (`REACH`) on each side of the screen, or a piece, and may keep as much again; one motion places it once,
for the screen that will follow (`Shown`).

**Accepted:** with 250 columns nearly every page places the window (2 ms before for most, 40 to 90 for some), and every twentieth line down takes
15 ms: [kept-lines-are-moved](kept-lines-are-moved.md). With a screen of 100 rows and 250 columns a page to and fro takes 25 ms.

**Verified 2026-12-27:** 6 red commits proven. CPU time in the release program, before and now, 5,000 records: 250 columns to a line 163 and 16 ms,
`G` 102 and 15, page down scrolled sideways 44 and 14; 100 columns to a line 61 and 11; 8 columns 12 and 4. An opus review with 350,000 random steps
and 65,000 table layouts found no difference in what is shown, and one regression in cost beside paragraphs of 70 KB and more (47 ms for each `n`,
1 before), mended before the merge. Full `ci` of the three joined (cd346a08): passed, 12,546 tests.
