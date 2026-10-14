# A table cell is as wide as its graphemes

As a reader of a table with text in any script
I want each cell padded to the width its text is drawn at
so that the column rules line up and every character of the row maps
to a cell on screen.

## Refinement

* Found 2026-10-14 by the property test `anything_lays_out_validly`
  (`crates/codeless-layout/tests/props.rs`) on a random seed, in an
  unrelated branch; it fails on `main` too with the input pinned:
  `md = "| a | b |\n|---|---|\nᤳ𑶓"`, width 1. The last line is a
  table row (GitHub's tables take a following line without a pipe as
  a row). `ᤳ𑶓` is U+1933 and U+11D93, the second a spacing mark that
  joins the first into one grapheme cluster.
* What it does: the row is laid out as ` ᤳ𑶓 │   `, padded as if the
  cell were two columns wide, while the line's own width, measured by
  grapheme, is 7 against 8 for the header; source offset 27 (the
  row's end) maps to column 8 of a line 7 wide, which breaks
  "every offset maps to a cell on a line, at most at its end".
* Where to look: the table code measures text with
  `codeless_text::width_of` (`Row::text` and the cell wrapping in
  `crates/codeless-layout/src/table.rs`, `wrap_cell`), elsewhere
  layout measures by `graphemes` and `grapheme_width`. One of them
  sums the widths of characters where the other takes the cluster's.
  Find which measure the rest of layout (and the terminal writer)
  draws by, and make the table measure the same way, for the natural
  width, shrinking, wrapping and padding alike. Do not change the
  measure used everywhere else.
* Split roles: it touches layout's source mapping.

## Acceptance criteria

- [x] A test with the pinned input, at widths 1, 8 and 80: every
      source offset maps to a cell at most at its line's end, and
      the row's column rule is in the same column as the header's.
- [x] A test that a cell holding a cluster of a base and spacing
      marks (and one with a base and a zero-width combining mark) is
      padded to the cluster's width at natural width and when the
      table shrinks and wraps.
- [x] `anything_lays_out_validly` and the other layout property tests
      pass at `PROPTEST_CASES=3000`.

## Execution notes

* **Crates:** codeless-layout (`table.rs`), perhaps codeless-text
  (the width functions, no behaviour change there).
* **Commands:** none new; `doc.layout` and the viewer show the fix.
* **Depends on:** table-natural, table-shrink-wrap.
* **Model:** sonnet, split roles (one agent the red tests, a second
  the fix without editing them).

## As built

The story's first diagnosis was wrong: `width_of` and the line measure
agree, and both sum per grapheme cluster. The cause is that cluster
boundaries depend on what comes before. U+1933 and U+11D93 are marks,
so a cell that starts with them has a cluster of its own when measured
alone (width 2), but once the cell is drawn after its padding space the
space, U+1933 and U+11D93 form one cluster of width 2. The cell was
counted as 2 columns and the padding space as 1, so the row was drawn
one column narrower than the table's column widths said.

`Builder::scratch`, which lays out a table cell on its own, now
measures every line of the piece as following a space (`follows`, the
initial "last grapheme" of its lines and of the measure of a grapheme
alone on a line), as the cell is always drawn after its padding. The
cell then adds the width the line draws it at, for natural width,
shrinking and wrapping alike. `longest_word` measures through a
scratch builder for the same reason. Builders for ordinary blocks are
unchanged, and so are the width functions in `codeless-text`. A
key-value label, drawn first on its line, is also measured after a
space; that is exact only when a context prefix ends in one.
