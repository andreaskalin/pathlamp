# Formulas within a line are drawn

As a reader of documents with formulas
I want the formulas within a sentence drawn too
so that a paragraph full of symbols can be read as it was meant.

## Refinement

* **To be adjusted after mathematics**, against what it and the stories split from it have
  built (2026-12-27). The points are from before the split.
* There already then: the SVG and its limits (formula-svg), the bitmap and the store (formula-bitmaps),
  the placing (pictures-in-the-viewer), `DrawnId` with a place for a span (room-for-pictures), and a
  search that opens one formula of a paragraph (formula-in-a-paragraph).
* An inline formula gets one row. Layout treats it as one unbreakable
  word, as wide as the picture in cells.
* Its baseline is the text's baseline as near as the font size gives;
  formula-svg gives how far the formula goes below it (`depth`).
* `E = mc²` was readable in a cell of 9 × 17 pixels. A fraction is not:
  a formula that needs less than 70 % of the text size to fit in the row
  shows its source.
* A paragraph is laid out again when its formulas are ready. All formulas
  of a paragraph arrive together, so that it moves once.
* The top line of the screen keeps its text when paragraphs above it
  change height.
* A formula shown as its source has LaTeX's syntax colours (tex-colours).
* The selection and the cursor are not shown under a picture, where its ink would not be seen: a
  formula within a line needs a way of its own, since it may have no blank columns beside it.

## Acceptance criteria

- [ ] A paragraph with short formulas shows them in the line, with the
      text wrapped round them, in a table cell and a list as well.
- [ ] A formula too tall for a row, a wrong one, and every one where
      pictures do not work show their source.
- [ ] A document with 500 inline formulas opens at once, and the text at
      the top of the screen does not move when they arrive.
- [ ] A selection over a formula copies its source, dollar signs included.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-layout, pathlamp-tui.
* **Depends on:** mathematics, formula-in-a-paragraph, tex-colours.
* **Commands:** none new.
* **Split roles** (P100).
* **Model:** opus.
