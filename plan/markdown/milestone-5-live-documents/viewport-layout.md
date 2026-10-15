# Laying out only what is near the view

As a reader
I want a 50 MB log or a 100 000-line source file to show its first
screen at once and scroll without a pause
so that opening a large file costs what the screen costs, not what
the file costs.

Split from large-files on 2026-10-15, when markdown 5 was adjusted
against the code. The first half (large-files, now the compact layout)
makes every laid-out line cheap; this half stops laying out lines
nobody is looking at.

## Refinement

* *What is there.* `codeless_layout::layout_blocks(document, width,
  options, glyphs, previous, &[BlockId])` lays out a chosen set of
  top-level blocks and reuses the lines of the others from a previous
  layout: the incremental layout `docs/architecture.md` promises
  ("Layout is incremental by block") exists in the pure crate. The
  view never uses it: `show_document!` (`codeless-tui/src/view.rs`)
  makes a closure that calls `layout(&whole, …)`, and `DocView.top`
  and `DocView.cursor` are indices into `layout.lines`, which about
  fifty places in `view.rs`, `motion.rs`, `mouse.rs`, `column.rs`,
  `column_motion.rs`, `selection.rs`, `search_marks.rs`, `tokens.rs`
  and `dir_pane.rs` read.
* *The window.* `DocView` keeps a layout of a **window** of
  consecutive top-level blocks, `first_block..last_block`, chosen so
  that its lines cover at least two screens above the top line and
  three below. `layout.lines` is the window's lines; `top` and
  `cursor` stay indices into it, so the fifty readers are unchanged
  as long as what they look at is in the window, which every motion
  guarantees before it reads: a motion that would leave the window
  slides it (lays out the blocks needed, drops the blocks that are
  more than two screens away, through `layout_blocks` with the old
  layout as `previous`, so nothing in the window is laid out twice),
  then moves. A `line` block is one top-level block per source line,
  so the window of a source file is a few hundred lines, whatever the
  file.
* *What needs the whole document.* `G`, `50%`, `view.goto
  target=line`, `nav.goto`, a search hit, a mark, `nav.back`: they
  name a source line or offset; the block that holds it is found by
  binary search over the top-level blocks' source ranges
  (`Document.blocks`, in order), the window is laid out around it,
  and the view shows it. The percent in the status line and
  `view.info` come from the source line over the line count
  (`percent_of_line` exists), not from layout lines. `last_top` (the
  last top the view may scroll to) is computed when the window holds
  the last block, else the window slides first. The TOC, the hints
  and the link focus (`view.goto target=link`) work on the window:
  a link outside it is reached by sliding to its block first (the
  links come from the document, not the layout). Search marks are
  drawn for the window's lines; `tokens.rs` already asks for the
  viewport's source lines.
* *The small document* is one window: a document whose blocks all fit
  in the window behaves exactly as today, and every existing TUI test
  must pass unchanged. That is the regression net.
* *What is not changed.* `codeless render` still lays out the whole
  document (it prints it all). `codeless-layout` is not changed unless
  `layout_blocks` needs a cheaper "reuse" path for the sliding window;
  if it does, that is a pure change under the same API. The core and
  the document model are untouched: this is view state, which belongs
  to the client ("the core never assumes rows and columns").
* *Risk.* This is at the 8-point ceiling. If, during execution, the
  fifty readers turn out to need a second indexing scheme (a global
  line number per layout line), stop and split: the window with the
  pager motions and jumps first, the column cursor, selection and
  mouse hit-testing second; never grind through.

## Acceptance criteria

- [ ] Opening a generated 100 000-line `text` fixture lays out at
      most the window's blocks (a counting layout closure in the test:
      the number of blocks laid out for the first frame is bounded by
      a constant times the screen height, not by the file) and the
      first frame is shown within a wall-clock ceiling in the test.
- [ ] `G`, `50 %`, `120 G`, `view.goto target=line value=99999`,
      `search.start` for a pattern on the last line, `mark.jump` to a
      mark far away and `nav.back` all land on the right source line,
      shown with its text and line number, and the frame after each
      shows a window that holds it.
- [ ] Scrolling by line, half page and page from the top to the
      bottom of the 100 000-line fixture and back never lays a block
      out twice while it stays in the window, and the number of blocks
      laid out in total is bounded by a constant times the lines
      scrolled over.
- [ ] Every existing TUI test and snapshot passes unchanged: a
      document that fits in one window behaves as before, including the
      column cursor, selections, mouse clicks, hints, the TOC and the
      record view.
- [ ] Property test: for any document of 1 to 2 000 `line` blocks and
      any sequence of motions and jumps, the source line under the
      cursor after each step equals what the whole-document layout of
      today gives (the old path kept in the test as the oracle), and
      the cursor line is always inside the window.

## Execution notes

* **Crates:** codeless-tui (`view.rs`: the window in `DocView`,
  `lay_out`, `show_line`, `last_top`, `position`; `motion.rs`;
  `search_marks.rs`, `tokens.rs`, `hints.rs`, `toc.rs`, `mouse.rs`,
  `column.rs`, `selection.rs` where they index lines), codeless-layout
  only if `layout_blocks`'s reuse needs to be cheaper.
* **Commands:** none; `view.scroll`, `view.goto`, `view.info`,
  `view.render` serve it.
* **Depends on:** large-files (the compact layout) first, so that the
  numbers measured after it say how much this story still has to
  bring; it may turn out smaller.
* **Model:** opus.
* **Points:** 8.
* **Split roles:** yes: layout's source mapping is what the window
  slides under, and the oracle property is the net.
