# The rows of a table are laid out some at a time, and `render` writes them so

As a reader of data files
I want `pathlamp render` of a large table to need little more memory than the file's document
so that it can be used in a pipe.

## Refinement

* Split from [large-tables-open](large-tables-open.md) on 2026-12-26: the second of five, after
  [table-measured-without-layout](table-measured-without-layout.md). `render` of a CSV file of 5 MB takes
  4.7 s and 2.9 GB today. It is the first user of the new pieces; the viewer keeps its own until
  large-tables-open.
* **Settled:**
  * A piece is consecutive rows up to some 512 cells or 16 KiB of source, at least one row; the header and
    its divider are in the first. By cells and not by rows: 32 rows of 250 columns are 8,000 cells.
  * Only a table at the top level is cut; one in a list or a quote stays whole.
  * `Cut` in `crates/pathlamp-layout/src/pieces.rs` has the first row of each piece. `Pieces` carries the
    measure and the plan, and is made for a width, the block modes, the tab width, the width of ambiguous
    characters, `join_lines` and the glyphs; not for `wrap_lines`, which changes at each sideways scroll.
  * The `TableLayout` entry is in every window that holds a part of the table.
  * Rows without text (`,,,,`) have the end of the row before as their source, so pieces may start at the
    same offset: lines are given to their piece by `Line::row`.
  * `render_file` takes the document as it is and not through JSON; a batch of pieces is laid out, written
    and dropped, and gets only its own colours.

## Acceptance criteria

- [ ] Any split of the pieces, with or without a window before, put together is `layout`; so are the
      heights (property: rows without text, short rows, quoted line breaks, blank lines between records).
- [ ] Every window with a part of a table has its entry, once.
- [ ] To lay one piece out allocates the same, within a tenth, in a table of N rows and of 8N.
- [ ] `render` prints what it did, byte for byte, plain and in colour, for CSV, markdown and source, and
      quit-if-one-screen decides as before.
- [ ] The peak memory of `render` of a CSV file is at most 1.5 times that of its document.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp. **Split roles** (P100).
* **Points:** 5. **Model:** opus.
