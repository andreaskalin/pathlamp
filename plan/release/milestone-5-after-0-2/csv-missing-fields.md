# A small CSV file with one wide record does not take gigabytes

As a reader of files that others wrote
I want no small file to use up the machine's memory
so that opening a file is always safe.

## Refinement

* **Found 2026-12-26** by table-of-missing-cells; older. `parse_table` in
  `crates/pathlamp-source/src/table.rs` fills every record up to the widest one, with no limit. A file
  of 4 kB with 1,000 fields in one record over 1,000 records `x` takes 707 MB and prints 6 MB by
  `pathlamp render`; four times that for twice the file.
* The markdown parser's rule since that story: rows are filled up unless they miss more than 8 cells
  for each byte of the table; above that a row holds its cells up to the last with text. The layout
  and the view draw such rows. The same rule here should be enough: one place for the rule, if the
  crates allow it (both are pure and neither may depend on the other).
* A CSV file is often sparse in earnest, with many empty fields that are written: those have a comma
  each, and are not missing.
* **Settled by the orchestrator, 2026-12-26:** only fields that are not written are missing, and a row
  that is not filled up keeps all the written ones, empty ones too (a byte each): sparse files are
  not cut. The header row is always as wide as the table. The rule's number is a constant of its own
  here: sharing it would change the model's crate for one number. The widths of the columns are
  counted in one pass over the fields, not columns times records.

## Acceptance criteria

- [x] The cells made from such a file are in proportion to its size, by a count; TSV too.
- [x] Every field is shown, the first column stays in place when scrolled sideways, and `view.record` shows a short record with
      all the header's names.
- [x] Ordinary files are drawn as before.

## Execution notes

* **Crates:** pathlamp-source. **Split roles** (P100). After table-of-missing-cells.
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-26)

* `parse_table` fills records up unless they miss more than 8 cells for each byte of the table; above
  that a record keeps the fields it has written. The header row is always whole. The columns' widths
  are counted in one pass.
* 4 kB: 1,001,000 cells before, 2,000 now; `render` 708 MB of memory, now 26, and 6.0 MB of output,
  now 21 kB. 64 kB: 134 MB.
* Ordinary CSV files are heavy too, by cells and not by this fault: large-tables-open.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 3 of 3; the full `ci` as above.
