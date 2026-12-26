# Formulas within a line are drawn

As a reader of documents with formulas
I want the formulas within a sentence drawn too
so that a paragraph full of symbols can be read as it was meant.

## Refinement

* An inline formula gets one row. Layout treats it as one unbreakable
  word, as wide as the picture in cells.
* Its baseline is the text's baseline as near as the font size gives;
  mathra tells how far the formula goes below it.
* `E = mc²` was readable in a cell of 9 × 17 pixels. A fraction is not:
  a formula that needs less than 70 % of the text size to fit in the row
  shows its source.
* A paragraph is laid out again when its formulas are ready. All formulas
  of a paragraph arrive together, so that it moves once.
* The top line of the screen keeps its text when paragraphs above it
  change height.
* A formula shown as its source has LaTeX's syntax colours.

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
* **Depends on:** mathematics.
* **Commands:** none new.
* **Split roles** (P100).
* **Model:** opus.
