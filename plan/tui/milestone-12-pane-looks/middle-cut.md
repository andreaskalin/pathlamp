# A long name cut in the middle

As a reader of a narrow pane
I want a long name shortened in the middle
so that I can tell `very-long-module-name-for-parser.rs` from
`very-long-module-name-for-printer.rs`.

## Refinement

* A pure function in `codeless-text`: `cut_middle(text, width,
  mark)` returns text no wider than `width` terminal columns (wide
  characters count two, never split), keeping the start and the end
  and putting `mark` (`…`, or `..` in Ascii) between them; the end
  keeps at least the extension when there is room.
* Used by dir-tree-look; the toc keeps its end cut.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] Property test: for any text and width ≥ 3, the result is at most
      `width` columns, starts with a prefix of the text and ends with a
      suffix of it, and equals the text when the text fits.
- [x] `very-long-module-name-for-parser.rs` and `…-printer.rs` at width
      26 give different results, both ending in `.rs`.
- [x] Wide characters are never split and never overflow the width.

## Execution notes

* **Files:** `crates/codeless-text/src/` (new function), tests.
* **Depends on:** nothing open.

## As built

* `codeless_text::cut_middle(text, width, mark, options: WidthOptions) -> String`
  (in `crates/codeless-text/src/cut.rs`); takes `WidthOptions` like the
  crate's other width functions.
* Fits: unchanged. Otherwise start + `mark` + end, cut at grapheme
  boundaries, so a wide character that would overflow leaves its column
  unused. The end keeps the extension (from the last `.`, not the first
  character) when it fits with a column to spare for the start; else the
  start and end share the room, the start getting the odd column.
* `width` narrower than `mark`: the longest prefix of the text that fits
  (no mark). `width` equal to the mark's width: just the mark.
* Not wired into any pane (dir-tree-look does that).
