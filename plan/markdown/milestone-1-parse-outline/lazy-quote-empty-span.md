# A lone `>` on a lazy quote line keeps its text

As a reader
I want every piece of text to have the source it came from
so that selection and the mouse reach it.

## Refinement

* Bug found by the property written for markdown 2's
  `list-escape-unmapped` (2026-10-10): the markdown `"> **\n\t> "`
  gives the text `>` an empty source range. The line is a lazy
  continuation of the quote, so its `>` is text, not a quote marker;
  the paragraph's end is trimmed by `trim_end` in
  `crates/codeless-markdown/src/blocks.rs`, which takes a trailing
  `>` for a marker.
* The property `tab_literal_props` skips texts made only of `>`,
  with a comment naming this story; the fix removes that exclusion.
* A different cause from the tab start column: this is about where
  a block ends.

* **As built (2026-10-10):** a paragraph's last line is text, never
  a marker (`trim_end` is called with no markers for a paragraph, as
  for code and HTML), and a container is never trimmed back past the
  end of its last leaf (`Ctx::content_end`). Also fixed by the same
  rule: `"> a\n\t>"`, a nested quote and a list in a quote.

## Acceptance criteria

- [x] The input is a named regression test: the text `>` has a
      range of one byte, the byte of its `>`.
- [x] `tab_literal_props` no longer excludes `>` and passes with
      `PROPTEST_CASES=5000`, as do the markdown properties.
- [x] A quote whose last line really ends in a marker with nothing
      after it still ends before the marker (the case `trim_end` is
      for), as a test.

## Execution notes

* **Crates:** codeless-markdown.
* **Commands:** none.
* **Depends on:** blocks; markdown 2 list-escape-unmapped (its
  property).
* **Model:** sonnet.
