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
* **Measured again 2026-12-27**, after large tables were laid out near the screen: CPU is no longer the trouble (256 kB: 0.5 s at most), memory is. A file of 256 kB
  holds 337 MB whole when three quarters of it are the wide cell, 578 MB when the short fields are as many bytes; the piece with the header, which the viewer
  lays out first, 225 and 354 MB. It grows 2.6 to 2.9 times for twice the file. The bounds of table-padding-cost do not hold for this shape either.
* **Settled 2026-12-27:** 256 bytes for each byte hold for a file that is mostly the wide cell. A plain CSV file of one-character fields takes 324 to 352, so
  the bound for the other mixes is 512. A theme of the reader's own that underlines `table.border` may show the joined blanks: accepted.

## Acceptance criteria

- [x] For that shape at 64, 128 and 256 kB the memory held grows at most 2.5 times for twice the file, and is at most 256 bytes for
      each byte of it when it is mostly the wide cell, 512 with other shares.
- [x] Every word is shown, and an ordinary table is as before (property against the lines of today).
- [x] The bounds of table-padding-cost hold.

## Execution notes

* **Crates:** pathlamp-layout, and `of_record` in pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** opus.

**Verified 2026-12-27:** 1 red commit proven (4 tests). Memory of the layout: 9.9, 23.5 and 57.4 MB at 64, 128 and 256 kB (45, 115 and 337 before), 151 to 218 bytes for each of the file's;
with other shares 21.2, 48.7 and 115.4 MB, at most about 440. Twice the file takes 2.3 to 2.4 times as much; for files well above 256 kB it will pass 2.5. Accepted: `render` prints 4 to 8 times
more for this shape, for the wide cell is wrapped narrower; coloured output of a capped table has fewer escape sequences and the same text. `of_record` needed no change. Full `ci` of the five joined (dff70d5a): passed, 13,034 tests.
