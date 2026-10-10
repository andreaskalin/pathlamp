# An HTML block in a list does not overlap what follows

As a reader
I want every block's source range to be its own
so that the current line, selection and links point at the right
text after an HTML block.

## Refinement

* Bug found by the property test
  `markdownish_text_never_panics_and_ranges_are_valid` (2026-10-10,
  random; seen during core 5's CI run): the markdown
  `"1. - <div>\n\t\t#\n\n#>"` parses to a list whose HTML block,
  items and lists all end at offset 17, while the paragraph after
  them starts at offset 16. Siblings overlap by one byte.
  `codeless run doc.blocks` on that input shows it.
* The HTML block's end comes from the parser's position for a block
  that is closed by a blank line and then followed by text that
  starts with `#>`; the ranges of its ancestors are widened to it.
  Find where the end is computed (`codeless-markdown`'s conversion
  from comrak's source positions) and why it reaches into the next
  block.
* The proptest seed is
  `cc 8f1b3495873ac25a4cef2e970b607c9c036e6a00c07e2f657d9f7b5f2412d643`;
  commit it to `tests/props.proptest-regressions` with the fix, and
  the input as a named unit test.

## Acceptance criteria

- [ ] The failing input is a named regression test: no two sibling
      blocks overlap, and every child lies within its parent.
- [ ] The HTML block's range ends where its text ends (the end of
      line 2), and the paragraph `#>` starts at its `#`.
- [ ] `markdownish_text_never_panics_and_ranges_are_valid` passes
      with `PROPTEST_CASES=5000`.

## Execution notes

* **Crates:** codeless-markdown.
* **Commands:** none (seen through `doc.blocks`).
* **Depends on:** blocks.
* **Model:** sonnet.
