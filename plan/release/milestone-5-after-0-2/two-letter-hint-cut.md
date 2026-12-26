# A hint of two letters is shown whole

As a reader who follows links by hints
I want to see all the letters of a label
so that I can type it.

## Refinement

* **Found 2026-12-26** by wrap-off-in-results; older. When only one cell of a link is on the screen
  and other text follows it, that text is painted over the second letter of its label: a link of
  one character, and, since that story, a link whose last cell is at the left edge of a row that is
  scrolled sideways.
* The label is painted with its run, in `render_body` in `crates/pathlamp-tui/src/view.rs`; the runs
  after it come later. Settled: labels are painted after the row's text. At the right edge a label
  starts as far left as it needs to be whole.

## Acceptance criteria

- [ ] A label of two letters on a link of one cell is whole, with text after it, at the left edge and
      at the right.
- [ ] Two links of one cell beside each other: both can be told and followed; what is drawn is said
      in the test.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After wrap-off-in-results.
* **Points:** 1. **Model:** sonnet (writer), sonnet (implementer).
