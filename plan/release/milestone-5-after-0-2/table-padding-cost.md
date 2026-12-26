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

## Acceptance criteria

- [ ] The memory and the output for the files above are in proportion to the file, or bounded, in a
      quote and a list too, by a count and not by time.
- [ ] Every word is shown, and the end of the wide cell is reached by scrolling sideways.
- [ ] Ordinary tables are drawn as before, exact rows.

## Execution notes

* **Crates:** pathlamp-layout, perhaps pathlamp-tui. **Split roles** (P100). After
  table-of-missing-cells.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
