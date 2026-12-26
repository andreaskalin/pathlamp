# Mermaid diagrams are drawn

As a reader of design documents
I want a `mermaid` code block shown as its diagram
so that I need no browser to understand it.

## Refinement

* **Provisional**, written before drawing-study: the study decides the
  way, the order and the points, and splits what is larger than 8.
* First in the order of wishes (Andreas, 2026-10-27, and again
  2026-12-26: before the language servers).
* Rendering is a job; until it is done, and where it fails or the
  terminal cannot show it, the block's source is shown as today.

## Acceptance criteria

- [ ] A document with a mermaid block shows the diagram where the terminal
      can, and its source where it cannot.
- [ ] A diagram that is wrong, huge or slow neither hangs nor crashes the
      viewer, and its source is shown.
- [ ] The source of a drawn diagram can still be reached, searched and
      copied.

## Execution notes

* **Crates:** decided by drawing-study.
* **Depends on:** drawing-study.
* **Split roles** (P100).
* **Model:** opus.
