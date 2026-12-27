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

* **Settled 2026-12-27, the interface:** `pieces(document, options)` stays as it is, for the viewer until
  large-tables-open. A new `pieces_with_tables(document, width, options, glyphs) -> Pieces` cuts tables too, and
  holds the measure and the plan of each table it cut. `layout_pieces` and `heights_pieces` take either; with
  other widths, block modes, tab widths, ambiguous widths, `join_lines` or glyphs than those it was made for they
  panic in a debug build. A table of one piece is not cut. `render` uses the new one, and nothing else does.
* A table with a tab in every cell takes up to twice the time in `render` since table-measured-without-layout
  (1 MB: 0.4 to 0.6 or 1.0 s of CPU): such cells are laid out to be measured. Rare, in proportion to the
  file, and accepted.

* **Settled after the tests:** `render_file` goes on giving the lines as they are now: the output is small
  beside the document. The bound of 1.5 times holds in colour as well. Of a piece's 16 KiB the source is counted
  from the start of its first row to the start of the next piece.

## Acceptance criteria

- [x] Any split of the pieces, with or without a window before, put together is `layout`; so are the
      heights (property: rows without text, short rows, quoted line breaks, blank lines between records).
- [x] Every window with a part of a table has its entry, once.
- [x] To lay one piece out allocates the same, within a tenth, in a table of N rows and of 8N.
- [x] `render` prints what it did, byte for byte, plain and in colour, for CSV, markdown and source, and
      quit-if-one-screen decides as before.
- [x] The peak memory of `render` of a CSV file is at most 1.5 times that of its document.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp. **Split roles** (P100).
* **Points:** 5. **Model:** opus.

**As built:** `pieces_with_tables` cuts a table and holds its plan; `layout_in_parts` lays a document out a part at a time, and `render` uses it.

**Verified 2026-12-27:** 8 red commits proven. `render` of 5 MB, the same output: a CSV file 2.9 s and 2.1 GB, now 2.1 s and 275 MB; markdown 4.7 s and 2.4 GB, now 1.6 s and 576 MB. No review of its own: what is drawn is held by properties and pins. Full `ci` of both at b3a01290: passed at the first try, 1,161 test programs.
