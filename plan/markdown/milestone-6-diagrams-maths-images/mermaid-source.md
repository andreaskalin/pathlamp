# The source of a drawn block is a key away

As a reader who sees a diagram
I want to switch to its source, and to find and copy text in it
so that drawing it hides nothing from me.

## Refinement

* `view.draw enabled?` switches the drawn block under the cursor between
  drawing and source; with the cursor elsewhere, the whole document. Same
  shape and same lifetime as `view.wrap`.
* Search looks in the source, as today. A jump to a match inside a drawn
  block switches that block to its source, so the match can be seen. It
  stays so until it is switched back.
* Copying a selection that covers a drawn block gives the block's source.
* The rule holds for every kind of drawing: formulas and pictures of
  this milestone use it unchanged.
* The key is chosen with the others in the profiles: an unmodified one.
* **Contract (the orchestrator, before dispatch):** `view.draw`.

## Acceptance criteria

- [ ] `view.draw` on a drawn block shows its source, and again shows the
      drawing; the result names the block and what is shown now.
- [ ] `search.next` to a match inside a drawn block shows the source with
      the match marked and the cursor on it.
- [ ] `sel.yank` over a drawn block copies its source, fences included.
- [ ] After a switch the cursor stays in the block, and the row the block
      begins on does not move when there is room for it.
- [ ] The command is bound to an unmodified key in every shipped profile
      and is in the help.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-keymap, pathlamp-core.
* **Depends on:** mermaid-diagrams.
* **Commands:** `view.draw`.
* **Split roles** (P100).
* **Model:** opus.
