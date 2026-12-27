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

- [x] `sel.get` and `sel.yank target=selection`, by characters, by lines and
      with the mouse, over any row of a drawing give the block's source,
      fences included, as `doc.text` gives it; from the text above into it
      they give that text and the whole block. The whole frame is marked.
- [x] `sel.yank target=line` on a drawing gives the block's source.
- [x] In a block shown as its source a selection copies as in any code
      block: not drawn yet, cannot be drawn, `view.draw` false, `=`.
- [x] A drawn block in a list and in a quote gives the file's text, the
      prefixes included.

## Execution notes

* **Crates:** pathlamp-tui.
* **Tests that change**, by the test writer: the half on copying of
  `drawn_search_copy.rs`.
* **Depends on:** mermaid-diagrams.
* **Split roles** (P100).
* **Model:** opus.

## As built

* By characters, and with the mouse, a drawing is its block from the opening to
  the closing fence; by lines, and with `target=line`, it is the whole lines of
  the file, so the prefix of a quote or a list is on the first line too.
* The ends of the selection stay where the reader put them, and only what is
  selected is widened: shown as its source again, the block has the reader's own
  selection. `DocView::is_a_drawing` says whether a block is a drawing now.

**Verified** 2026-12-27 by the orchestrator: the diff read; `xtask red` 7 of 7;
the full `ci` at `efa7dd10`; the property test holds for any text, ends and
width: a drawing is selected whole or not at all, and what is painted, returned
and copied agree.
