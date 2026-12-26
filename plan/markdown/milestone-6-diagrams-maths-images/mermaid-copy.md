# Copying a drawing copies its source

As a reader who sees a diagram
I want a copy of it to be the text it was drawn from
so that what I paste is a diagram again.

## Refinement

* Split from mermaid-source on 2026-12-26.
* A row of a drawing leads to the code of its block, without the fences,
  and a selection by characters gives an arbitrary piece of that code. So
  a selection that touches a drawing is widened to the whole block. In
  `range_of` of the viewer's `selection.rs`, so that what is painted, what
  `sel.get` says and what is copied agree.
* **Contract** (the orchestrator, before the tests): `sel.get` and
  `sel.yank`: a selection that touches a drawn block covers the block's
  whole source, fences included; `sel.yank target=line` on one is the
  block's source (as vim takes all of a closed fold).

## Acceptance criteria

- [ ] `sel.get` and `sel.yank target=selection`, by characters, by lines and
      with the mouse, over any row of a drawing give the block's source,
      fences included, as `doc.text` gives it; from the text above into it
      they give that text and the whole block. The whole frame is marked.
- [ ] `sel.yank target=line` on a drawing gives the block's source.
- [ ] In a block shown as its source a selection copies as in any code
      block: not drawn yet, cannot be drawn, `view.draw` false, `=`.
- [ ] A drawn block in a list and in a quote gives the file's text, the
      prefixes included.

## Execution notes

* **Crates:** pathlamp-tui.
* **Tests that change**, by the test writer: the half on copying of
  `drawn_search_copy.rs`.
* **Depends on:** mermaid-diagrams.
* **Split roles** (P100).
* **Model:** opus.
