# Formulas are known as formulas

As a reader of documents with formulas
I want pathlamp to tell a formula from a price
so that formulas can be drawn and ordinary text is left alone.

## Refinement

* Read: `$…$`, `$$…$$`, `` $`…`$ `` and a ` ```math ` block. comrak 0.55
  reads the first three; the fence is a code block to it. `\(…\)` and
  `\[…\]` are not read.
* comrak takes `$HOME/bin:$PATH` and `$A$B` for formulas. Our rule on top:
  the closing dollar sign is not followed by a letter or a digit, and the
  opening one does not follow one. What fails it stays ordinary text.
* A `$$…$$` or a fence alone in its paragraph is a `math` block;
  everything else is a `math` span. Both carry the TeX and the source
  range. Until they are drawn they look as they do today, dollar signs
  included, in a class of their own.
* Formulas in table cells, lists and quotes count. In code they do not.
* **Contract (the orchestrator, before dispatch):** the block and span
  kind `math`; the classes `math.block` and `math.inline`.

## Acceptance criteria

- [ ] `doc.parse` gives each form its kind, its TeX and its exact source
      range, also in a table cell, a list and a quote.
- [ ] `$5 and $10`, `$1,000`, `$HOME/bin:$PATH`, `$FOO and $BAR`,
      `echo $A$B` and `\$x$` hold no formula.
- [ ] Prices and shell variables put at random into ordinary text give no
      formula (property test).
- [ ] The text of a document with formulas is laid out as before this
      story; only the class differs.

## Execution notes

* **Crates:** pathlamp-model, pathlamp-markdown, pathlamp-layout,
  pathlamp-theme.
* **Depends on:** nothing.
* **Commands:** `doc.parse`, `doc.blocks` (a new kind).
* **Split roles** (P100).
* **Model:** sonnet.
