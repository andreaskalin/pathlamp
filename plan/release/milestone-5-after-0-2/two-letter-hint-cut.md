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
* **Settled 2026-12-28, when the tests were written:** the labels of a row stay in the order of their links. Each starts at the first cell of its link that is seen, or right after the label before it if that is further
  right; when they would pass the right edge, those that touch move left together, only as far as needed. A row with more labels than it has room for shows, from the left edge on, those that fit whole.

## Acceptance criteria

- [x] A label of two letters on a link of one cell is whole, with text after it, at the left edge and
      at the right.
- [x] Two links of one cell beside each other: both can be told and followed; what is drawn is said
      in the test.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After wrap-off-in-results.
* **Points:** 1. **Model:** sonnet (writer), sonnet (implementer).

**Verified 2026-12-28:** 13 red tests proven. `hints::draw` places the labels of a row after its text; it is the only mechanism (the loop that came with room-in-a-line is gone). A label over a picture or a formula covers its first cells; one wider than
its link goes on over the text after it. Review: 4,000 random documents, 18,806 rows, no label cut, out of order or outside the text; 3,772 labels typed led to their links. Full `ci` of the three joined (a5b6af5a): passed, 13,648 tests.
