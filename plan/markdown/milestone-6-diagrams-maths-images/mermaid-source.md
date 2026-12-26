# Drawing a block hides nothing from search and copy

As a reader who sees a diagram
I want to find and copy the text it was drawn from
so that drawing it hides nothing from me.

## Refinement

* `=` shows the whole file as written (markdown-as-written). This story is
  what happens without pressing it.
* Search looks in the source, as today. A jump to a match inside a drawn
  block shows that block's source, so the match can be seen; it is drawn
  again when the search is cleared.
* Copying a selection that covers a drawn block gives the block's source.
* The rule holds for every kind of drawing: formulas and pictures of
  this milestone use it unchanged.

## Acceptance criteria

- [ ] `search.next` to a match inside a drawn block shows the source with
      the match marked and the cursor on it; `search.clear` draws it again.
- [ ] `sel.yank` over a drawn block copies its source, fences included.
- [ ] The row the block begins on does not move when there is room for it.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core.
* **Depends on:** mermaid-diagrams, markdown-as-written.
* **Split roles** (P100).
* **Model:** opus.
