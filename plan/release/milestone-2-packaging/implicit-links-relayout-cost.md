# Showing a large document's links lays out only what changed

As a reader opening a long markdown file that has implicit links
I want the links to appear without the viewer pausing
so that finding links never freezes it.

## Refinement

* **Found 2026-12-12** by implicit-links-first-cost. That story made
  the turn that collects the detection job lay nothing out when the
  job finds no links. When it finds some, the whole document is laid
  out again once (`view::reweave`, `crates/codeless-tui/src/view.rs`).
  On a 50 000-line (3.5 MiB) document with one implicit link in its
  first paragraph that turn takes 935 ms in a debug build and 190 ms
  in release (it was 4.1 s and 680 ms). What is left is the window
  layout itself, the same cost `view::follow` has when the file opens.
* **Two routes**, to choose after measuring:
  * an incremental relayout: only the blocks that got links are laid
    out again, the rest of the layout kept. Touches the layout and its
    source mapping: **split roles**.
  * the relayout as a job: main-loop territory, and a behaviour
    change (the links appear a moment later). Report to the
    orchestrator before building it.
* **Read first:** measure debug and release; name what in the window
  layout takes the time on this document, and whether opening the
  file (`view::follow`) has the same cost. If opening it does, the
  story may be about the first layout, not the links: report, and the
  orchestrator splits.
* **Measured 2026-12-12** (an opus agent, debug / release, the
  document of `implicit_links_budget.rs` with one link in its first
  paragraph): the reweave is 830-1130 ms / 130-157 ms, but the window
  layout of the two blocks on screen is only 17-19 ms / 3 ms. The cost
  is the height pass: `DocView::measure_lines` (`window.rs`) measures
  at least `CHUNK` = 64 top-level blocks (here 32 paragraphs of 500
  lines, about 1.1 MiB) where the screen needs 2, and every `lay_out`
  throws the height pass away and pays it again. Opening the file has
  the same cost (`view::follow`'s height pass 740-970 ms / 104-118 ms).
  With the reader at 80 % when the links come, the reweave measures
  every block above the window again: 2.36 s / 385 ms. The other part
  of the turn, a copy of the document at each `current_document`, is
  [current-document-cost](current-document-cost.md).
* **Route chosen** (the orchestrator, from the measuring; incremental,
  no job): (1) bound the height pass by the source bytes measured, not
  a 64-block floor (keep `short.max(CHUNK)` blocks but stop where their
  source passes a cap such as 64 KiB, at least one block): fixes
  opening and the reweave at the top; (2) a reweave keeps the height
  pass, measures again only the top-level blocks a new link falls in,
  recomputes the starts and lays the window out fresh: fixes the
  reader far down. Also fix `reweave`'s check `lines_upto(reach) ==
  before`, which fails for no reason when the document is longer than
  `reach` (compare `min(lines_upto(reach), reach + 1)`), and slides the
  window twice. Measured with both experiments and current-document-cost:
  108-119 ms / 24-27 ms. The relayout as a job was rejected (8 points,
  links a turn late, the turn structure changed).
* **Split roles** (the window's line counting beside the source
  mapping). **Points:** 5. **Model:** opus.

## Acceptance criteria

- [x] `crates/codeless-tui/tests/implicit_links_budget.rs` gets a case
      with implicit links: the turn that shows them stays within the
      build's budget (red before the fix).
- [x] The same with the reader far down (80 %) when the links come:
      the turn stays within the budget (to keep the jump out of the
      timed turns, open with `nav.implicit_links` off, jump, turn it
      on).
- [x] Opening a document of a few huge paragraphs measures no more
      blocks than the screen needs (a unit test in `window.rs`), and a
      reweave's kept height pass equals a fresh one (a window oracle
      property test); a reweave that changes no height slides the
      window once.
- [x] What took the time, which route was taken and why, with numbers
      before and after (debug and release), is in "As built".

## As built

**What took the time** (the "Measured" note above): the height pass.
`DocView::measure_lines` measured at least `CHUNK` = 64 top-level
blocks at a time, on the budget document 32 paragraphs of 500 lines
(1.1 MiB) where the screen needs two; every `lay_out` threw the pass
away, so opening the file and the reweave each paid it, and a reweave
with the reader far down measured every block above the window again.

**Route taken:** the incremental one the orchestrator chose, no job, no
change to `codeless-layout`, the contracts or the loop's turn:

* **The height pass is bounded by source bytes**
  (`crates/codeless-tui/src/window.rs`, `DocView::within_source`): a
  measure on to a line still takes `short.max(CHUNK)` blocks, but stops
  at the first block where their source (from `block_offsets`) passes
  `SOURCE` = 64 KiB, at least one block. Fixes opening a document of
  huge paragraphs and the reweave at the top.
* **A reweave keeps the height pass** (`DocView::kept`, `DocView::keep`,
  `lay_out_keeping`): when the new document has the same kind, block
  count and text, the view's measure is kept; the measured top-level
  blocks the new document has otherwise (derived equality on the
  blocks) are measured again, the starts counted anew as prefix sums,
  and the window laid out fresh. Another width or other options, or
  another text, measure anew as before. Link ids are counted in
  document order, so a block with an older link after the first new
  one also differs and is measured again: safe, and cheap unless a
  document has links in most blocks.
* **The reweave's check** compares `DocView::lines_through(reach)`: the
  lines to the end of the block that holds `reach`, exact on both
  sides. The suggested `min(lines_upto(reach), reach + 1)` was tried
  first and broke `a_reweave_that_changes_a_height_above_the_window_keeps_the_source_line`
  (a block above the window three lines taller, both counts past
  `reach`, so the view was put back by layout line, not source line).

**Numbers**, the turn that shows the links in
`crates/codeless-tui/tests/implicit_links_budget.rs` (50 000 lines,
3.5 MiB, one implicit link in the first paragraph), on a loaded
machine (another worktree ran its tests):

| Turn | Debug before | Debug after | Release before | Release after |
|---|---|---|---|---|
| Links come, reader at the top | 784 ms | 68-72 ms | 123 ms | 21 ms |
| Links come, reader at 80 % | 2 412 ms | 89-99 ms | 363 ms | 26 ms |

The budgets are 400 ms (debug) and 50 ms (release). What is left is
the window layout of the two 500-line blocks on screen and the copy of
the document at `current_document` (current-document-cost).

## Execution notes

* **Files:** `crates/codeless-tui/src/view.rs` (`reweave`),
  `crates/codeless-tui/src/window.rs`; tests in
  `crates/codeless-tui/tests/implicit_links_budget.rs`.
* **Depends on:** implicit-links-first-cost, current-document-cost.
