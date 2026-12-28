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

## Acceptance criteria

- [ ] A paragraph with short formulas shows them in the line, with the text wrapped round them, in a table cell and a
      list as well.
- [ ] The baseline of the formula is at the same pixel of the cell whatever is in it: `x`, `x_1`, `y^2`, `\bar{x}`.
- [ ] A formula too tall for a row, a wrong one, and every one where pictures do not work show their source.
- [ ] A document with 500 inline formulas shows its first frame as soon as one without (a budget test), and the text at the
      top of the screen does not move when they arrive.
- [ ] Another ink, font size and theme, a reload, and Ctrl-Z with `fg`: as for blocks.
- [ ] A resize makes no new picture.
- [ ] A selection over a formula copies its source, dollar signs included.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-core, pathlamp-tui.
* **Depends on:** room-in-a-line, tex-colours.
* **Commands:** none new.
* **Points:** 4.
* **Split roles** (P100). Looked at in kitty at three font sizes and in two fonts before the merge.
* **Model:** opus.
