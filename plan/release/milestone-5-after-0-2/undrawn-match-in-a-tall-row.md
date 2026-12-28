# A match in a link's address in a tall table row shows the link

As a reader who searches a table
I want a match in text that is not drawn to show the text beside it
so that I see where in a long cell it is.

## Refinement

* **Found 2026-12-26** by the second review of table-padding-cost; older. A row of a table whose wide
  cell ends in `[lnk](zurl)`: a search for `lnk` goes to the line that draws it, a search for `zurl`
  to the first line of the row, 64 lines up. The same for a `nav.goto` on a closing `**`, a backtick,
  a `)` or the last `|`, and in a header row.
* `drawn_in_table_row` in `crates/pathlamp-tui/src/window.rs`: the position map answers with the next
  text, which is in the next row, or in the next cell on the row's first line.
* Settled: the line of the last text drawn before the place in the same cell; where the cell has none
  before it, that of the first text after it in the cell.
* **Settled 2026-12-28, after the tests:** markup that drawn text follows directly, with no blank between, is of that text: a match that begins on `[` or an opening `**` shows the word it opens, which may be on the line after the word
  before it. All other places in the cell go by the text before them, as above. With the column cursor on, the same line. Whether a capped table also scrolls sideways to the link is as for a match that is drawn.
* **Settled 2026-12-28, after the implementation:** a match that begins on blanks which are not drawn, because the cell wraps there, shows the word after them in the same cell, as before and as in a paragraph. Blanks at the end of a cell go with the text before them.
* **Review 2026-12-28** (opus; 575,854 places against the state before): three faults of the change, being mended: blanks before a word that opens with markup, a column past the end of a line in a quoted field, and the blank line above a markdown table.

## Acceptance criteria

- [x] A search for text in a link's address deep in a tall row shows the link, when its cell is the
      last of the row and when another follows, in markdown with the table capped and with wrap on.
- [x] A place in the bar after a cell shows the end of that cell; one in an empty cell shows the
      row's first line.
- [x] A place that is drawn is found as before.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After table-padding-cost.
* **Points:** 2. **Model:** sonnet, both.

## Verified

Merged 2026-12-28 (1273c877). Red proven: 8a530b66, 7e526c00, d013d4b5, 71e6753e and the first round of rel5-batch7. An opus review compared 575,854 places with the state before; its three faults are mended, and a check of the rule written apart found no difference in 14,276 places of small random tables. Full `ci`: 13,931 passed, 0 failed.
