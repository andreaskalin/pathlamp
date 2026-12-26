# Mathematics in TeX is drawn

As a reader of documents with formulas
I want formulas written in TeX shown as mathematics
so that I can read them without translating the markup in my head.

## Refinement

* **Provisional**, written before drawing-study: the study decides the
  way, the order and the points, and splits what is larger than 8.
* Second in the order of wishes: one of Andreas's projects needs it.
* Which delimiters are read (`$...$`, `$$...$$`, a `math` block) and
  which part of TeX is covered is settled with the study. A dollar sign
  in ordinary text must stay a dollar sign.

## Acceptance criteria

- [ ] A block formula and a formula within a paragraph are drawn where the
      terminal can, and shown as their source where it cannot.
- [ ] Prices and shell variables in ordinary text are not taken for
      formulas (property test).
- [ ] A formula that is wrong or not covered shows its source.

## Execution notes

* **Crates:** decided by drawing-study.
* **Depends on:** drawing-study.
* **Split roles** (P100).
* **Model:** opus.
