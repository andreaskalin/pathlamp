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
* **Points:** 5. **Model:** opus.

## Acceptance criteria

- [ ] `crates/codeless-tui/tests/implicit_links_budget.rs` gets a case
      with implicit links: the turn that shows them stays within the
      build's budget (red before the fix).
- [ ] What took the time, which route was taken and why, with numbers
      before and after (debug and release), is in "As built".

## Execution notes

* **Files:** `crates/codeless-tui/src/view.rs` (`reweave`),
  `crates/codeless-tui/src/window.rs`; tests in
  `crates/codeless-tui/tests/implicit_links_budget.rs`.
* **Depends on:** implicit-links-first-cost.
