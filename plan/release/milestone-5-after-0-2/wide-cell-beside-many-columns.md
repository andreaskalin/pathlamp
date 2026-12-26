# A wide cell beside very many columns costs in proportion to the file

As a reader of a file I did not make
I want a small CSV file to need little memory whatever its shape
so that it cannot stop the viewer.

## Refinement

* Split from [large-tables-open](large-tables-open.md) on 2026-12-26: the last of five. From the review of
  table-padding-cost: a first record with one wide cell and very many short fields, over records of one
  field: 128, 256 and 512 kB take 1.7, 7.8 and 20 s of CPU and 0.35, 0.8 and 2.35 GB: about the size to the
  power 1.5. A wide cell alone grows in proportion.
* The cap of the width trades W times the rows against (length / W) times the columns, each empty cell
  counted as 256 bytes (`EMPTY_CELL`). The rows as pieces take the first part away. For the second: in the
  further lines of a capped table a stretch of empty cells is one run with the same characters, and
  `EMPTY_CELL` is lowered to what it costs then.
* `render` has to print those blanks: its output keeps the shape, with a small constant.
* To look at: whether `table.border` has a background or an underline in a theme.

## Acceptance criteria

- [ ] For that shape at 64, 128 and 256 kB the memory held grows at most 2.5 times for twice the file, and
      is at most 256 bytes for each byte of it.
- [ ] Every word is shown, and an ordinary table is as before (property against the lines of today).
- [ ] The bounds of table-padding-cost hold.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
