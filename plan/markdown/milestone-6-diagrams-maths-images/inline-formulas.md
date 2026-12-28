# Formulas within a line are drawn

As a reader of documents with formulas
I want the formulas within a sentence drawn too
so that a paragraph full of symbols can be read as it was meant.

## Refinement

* **Adjusted 2026-12-28** against what mathematics and formula-in-a-paragraph have built. The room within a line is
  room-in-a-line, split off; this is the picture and the joining.
* All within a line are set in TeX's text style, `$$x$$` too.
* An inline formula gets one row. Its **baseline is the text's**: no terminal tells where that is, so it is a constant,
  a part of the cell's height, chosen from screenshots as the size of a letter was. `FormulaSvg::depth` says how far a formula goes below it.
* It is made smaller to fit the row above and below the baseline. One that would get less than 70 % of the text's size
  shows its source (`NotDrawn::TooTall`, new): `E = mc^2` was readable in a cell of 9 × 17 pixels, a fraction is not.
* As wide as its ink, in whole cells, with the rest shared on both sides.
* A formula knows nothing of the column of a table it is in: it is made for its size alone, and the layout decides whether it has room.
  So its picture does not depend on the width of the window.
* Those of a paragraph on the screen come in one job, so the paragraph moves once. The top line of the screen keeps its
  text when paragraphs above it change height, as for blocks.
* The same TeX in a block and in a line are two pictures.
* A formula shown as its source has LaTeX's syntax colours (tex-colours).
* **Decided by the orchestrator, 2026-12-28** (the code of room-in-a-line is there):
  * pathlamp-draw gets `formula_line_bitmap(set, look)`: one row, no columns to fit, `NotDrawn::TooTall` below 0.7. One wider than
    `MAX_BITMAP_SIDE` is `TooLarge`. A block's `formula_bitmap` does not change.
  * The baseline is at 0.77 of the cell's height, rounded to a whole pixel: the fonts we know have it at 0.73 to 0.80. To be judged in screenshots.
  * **Raised before it is made smaller** (decided from screenshots 2026-12-28, after the first implementation). What stops common
    formulas is the room below the baseline: `x_j` had 0.68 of its size and was source beside a drawn `x_i`, and at a limit of 0.5
    it was a tiny letter beside a large one, while there was room above. So the baseline of a formula may be 0 to H/8 pixels (rounded, H the
    height of a cell) above the text's, a whole number of them. It is the one that gives the formula the largest size, never over its whole
    size, and the lowest of those that do. The limit 0.7 stays. Then `x_j`, `a_{ij}`, `\log_2 n` and `\sum_{i=1}^n i` are drawn, and `\frac{a}{b}` is not.
  * One ink for all formulas, that of the class `math.block`: two colours would be two sets of pictures.
  * The core draws those that `formulas_in` gives and that have no lines of their own. The hook for tests stays, for sizes no formula has.
  * A formula within a line whose picture was dropped for the limit is blanks until it is made again, as a room is empty.
  * `doc.draw` stays for blocks: no new reason in the command API.
  * An opaque ground would hide the underline of a selection: the picture's ground is transparent, as a block's.
  * Known from room-in-a-line: 30,000 pictures in a document make a turn some 5 ms longer, since the map of drawings is made and
    compared each turn. Thousands of formulas are many-formulas-stop-nothing; this story may not make a turn worse with 500.

## Acceptance criteria

- [x] A paragraph with short formulas shows them in the line, with the text wrapped round them, in a table cell and a
      list as well.
- [x] The baseline of the formula is at the same pixel of the cell for all that fit there: `x`, `x_1`, `y^2`, `\bar{x}`.
- [x] One that reaches too far below it (`x_j`, `\log_2 n`, `\sum_i a_i`) stands higher by the fewest pixels that give it the largest
      size, at most an eighth of a cell.
- [x] A formula too tall for a row, a wrong one, and every one where pictures do not work show their source.
- [x] A document with 500 inline formulas shows its first frame as soon as one without (a budget test), and the text at the
      top of the screen does not move when they arrive.
- [x] Another ink, font size and theme, a reload, and Ctrl-Z with `fg`: as for blocks.
- [x] A resize makes no new picture.
- [x] A selection over a formula copies its source, dollar signs included.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-core, pathlamp-tui.
* **Depends on:** room-in-a-line, tex-colours.
* **Commands:** none new.
* **Points:** 4.
* **Split roles** (P100). Looked at in kitty at three font sizes and in two fonts before the merge.
* **Model:** opus.

## As built

* `in_line` in pathlamp-draw's `bitmap.rs` has the three constants: the baseline 0.77, an eighth to be raised by, the least size 0.7.
* The columns of one in a line are counted from the ink of its outlines and not from its advance: a lone `x` often had a cell too many.
* The store of the core (`draw/formulas.rs`) is shared: what a picture is of is its TeX and whether it has a room or is in a line.
* `drawn_on_screen` names the formulas on every line of a table's row, not only on its first.
* `\frac{a}{b}` and a matrix are source at ordinary font sizes; in very large cells (40 × 80 pixels) such a fraction is drawn.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for all 11 red commits; full `ci` with `main` in it: 13,715 passed; five stress
rounds pinned to one CPU, 275 tests each. The first `ci` was red: a property test took the baseline from ink that is too faint in a cell of 5 × 9; the picture was right, and the
test now measures with a rule on the baseline (20,000 cases). Looked at in kitty at three font sizes, both themes, and in Liberation Mono and DejaVu Sans Mono.
An opus review (1.2 million sizes, 140 hostile formulas, 2,300 walks of the viewer with real pictures against a fresh one, 45,000 formulas in one document, zellij in kitty)
said "mend first": blank formulas in a wrapped table row over the memory limit, and the cell too many. Both are mended with red tests; of 13 wrong changes to the code four mattered and were not caught, two of them only for test hooks: the other two have tests now.
Not tried: two panes side by side with such formulas, a font change while a selection is made.
