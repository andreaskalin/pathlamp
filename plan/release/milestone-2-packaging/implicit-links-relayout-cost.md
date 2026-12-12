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

- [ ] `crates/codeless-tui/tests/implicit_links_budget.rs` gets a case
      with implicit links: the turn that shows them stays within the
      build's budget (red before the fix).
- [ ] The same with the reader far down (80 %) when the links come:
      the turn stays within the budget (to keep the jump out of the
      timed turns, open with `nav.implicit_links` off, jump, turn it
      on).
- [ ] Opening a document of a few huge paragraphs measures no more
      blocks than the screen needs (a unit test in `window.rs`), and a
      reweave's kept height pass equals a fresh one (a window oracle
      property test); a reweave that changes no height slides the
      window once.
- [ ] What took the time, which route was taken and why, with numbers
      before and after (debug and release), is in "As built".

## Execution notes

* **Files:** `crates/codeless-tui/src/view.rs` (`reweave`),
  `crates/codeless-tui/src/window.rs`; tests in
  `crates/codeless-tui/tests/implicit_links_budget.rs`.
* **Depends on:** implicit-links-first-cost, current-document-cost.
