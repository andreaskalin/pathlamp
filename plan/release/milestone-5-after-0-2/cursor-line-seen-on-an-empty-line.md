# The cursor line is seen on an empty line too

As a reader who jumps to an empty line
I want to see which line it is
so that I need not press `j` or `k` to find out where I am.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 2, enter on an empty entry of a list): the file opens at the right line, 5/6 in the status line, and no row has a mark. A line with text is bold.
* The mark is the `cursor.line` overlay of the theme (`crates/pathlamp-tui/src/cursor.rs`, `style.rs`), a style on the line's text; an empty row has no text.
* **Settled:** as a blank row inside a selection has it (P53): one marked cell where the cursor's would be, when the row draws nothing and the cursor line is shown there. Bold is not seen on a blank cell, so that cell is reversed, by the way of the selection's cell (`selection.rs`, "one marked cell").
* The mark is there exactly when a line with text would have its own: not when the cursor line is hidden, and not in a selection or in the cursor mode, which draw their own cell.
* To look at first: rows that draw only a prefix (an empty line in a quote or a code block), line numbers and the marks' column beside it, a blank row above a heading, rows scrolled sideways; whether a copy or `view.render` of the text changes (it must not).

## Acceptance criteria

- [x] A jump to an empty line (a list's entry, `:N`, a search's or a mark's place) shows one marked cell on that row, in source, text and markdown, with and without line numbers, in every built-in theme and with `NO_COLOR`.
- [x] It goes when the cursor line moves or is hidden; a line with text looks as before.
- [x] The text of the screen and of a copy is the same as before.

## Execution notes

* **Crates:** pathlamp-tui. One implementer, test-first, and a fresh reviewer.
* **Points:** 1. **Model:** sonnet.

## Verification

* 2026-12-31. Red `b7f768fdd`, and after the review `be011962e` (an empty list item showed the cell on its marker).
* Reviewed at four widths, with and without line numbers: at most one cell, always on the cursor's row, and none on frames, rules, tables' dividers, diagrams and pictures. It is seen on the blank rows between paragraphs too, as `j` moves the line.
