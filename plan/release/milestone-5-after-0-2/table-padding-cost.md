# The padding of a table with one very wide cell costs little

As a reader of files that others wrote
I want no small file to use up the machine's memory
so that opening a file is always safe.

## Refinement

* **Found 2026-12-26** by the tests of table-of-missing-cells; older. Every row of a table is padded
  to the width of the widest cell of each column, so one wide cell costs its width times the rows,
  and nothing bounds it. `pathlamp render` of two columns, half of the file in one header cell and
  the rest in rows `| x | y |` (`main` after comrak-1, release build):

  | File | Output | Memory | Time |
  |---|---|---|---|
  | 8 kB | 2.0 MB | 25 MB | 0.1 s |
  | 16 kB | 8.0 MB | 46 MB | 0.3 s |
  | 32 kB | 32.1 MB | 123 MB | 1.1 s |
  | 64 kB | 128.2 MB | 410 MB | 4.1 s |

  Four times the cost for twice the file: 256 kB would take some 6 GB.
* **Goal:** what is laid out is in proportion to the file, or bounded low. Ordinary tables are drawn
  as now, bars and rules included. Nothing of the text is hidden.
* To look at when it is taken: padding kept as a number and written when a row is drawn; a column
  that is much wider than the screen wrapped at some width even where the table scrolls sideways;
  the rules above and below, which are as wide; what `render` writes, whose trailing blanks nobody
  sees. The way chosen in table-of-missing-cells may help.
* **Settled by the orchestrator, 2026-12-26, after the tests:** `render` drops trailing blanks already,
  and the megabytes lie between the wide cell and the next bar, so a cheaper way to keep the blanks
  is not enough. When the padding of a table is far out of proportion to its bytes, its columns are
  capped and the wide cells wrap at the cap; the table still scrolls sideways, and the blanks stay
  in the text. Ordinary tables are drawn as before. The number is set by the implementer inside what
  the tests leave (from 16 to 100 cells of padding for each byte) and said in the crate's notes.
* **Found by the tests, in this story:** the first column is frozen, and when it is as wide as the
  screen or wider nothing scrolls, so its end cannot be reached (0.2.0 has it). It is not frozen
  when it leaves fewer than 9 columns for the others (8 until the review).

## Acceptance criteria

- [x] The memory and the output for the files above are in proportion to the file, or bounded, in a
      quote and a list too, by a count and not by time.
- [x] Every word is shown, and the end of the wide cell is reached by scrolling sideways.
- [x] The end of a first column wider than the screen is reached.
- [x] Ordinary tables are drawn as before, exact rows.

## Execution notes

* **Crates:** pathlamp-layout, perhaps pathlamp-tui. **Split roles** (P100). After
  table-of-missing-cells.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-26)

* `scroll_cap` in `crates/pathlamp-layout/src/table.rs`: when a table's padding is more than 32 cells
  for each byte of its text, its columns are capped and the wide cells wrap at the cap, so that they
  save more than their further lines cost. The table still scrolls sideways.
* 4 to 32 kB of the story's shape give 0.11 to 0.87 MB of output and 24 to 35 MB of memory: in
  proportion. A CSV file with one wide cell **and** very many columns still grows faster than its
  size (512 kB: 15 s); noted in large-tables-open.
* The first column stays in place only where it leaves the others 9 columns, one more than the keys
  scroll by, so that no wide character is skipped.
* From the first review: a jump to a place in a table row of several lines (search, marks, `nav.goto`,
  back and forward) goes to the line that draws it, by the position map; before, to the row's first.
* Filed: click-keeps-the-view, undrawn-match-in-a-tall-row, csv-breaks-and-quotes.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 6 of 6 and 2 of 2; two opus reviews, which also
cover table-of-missing-cells and csv-missing-fields (ordinary tables as in `28570257` in 6,100 random
documents; over 2,000 jumps in tall rows); the full `ci` at `a3bc49bb`, `main` later only in `plan/`.
