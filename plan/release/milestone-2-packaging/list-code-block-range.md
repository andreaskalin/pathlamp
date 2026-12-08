# Code indented in a list item keeps its text

As a reader of a markdown file
I want a code block indented inside a list item drawn with its code
so that the commands of a numbered how-to are not an empty box.

## Refinement

* **Found 2026-12-08** by Andreas, reading `untracked/demos-2026-12-07.md`
  in codeless: the commands indented eight spaces under a numbered item
  showed as an empty box, and selecting it took one empty character.
  Reproduced headless on `main` (7bfbdbdb).
* **The cause:** comrak 0.55 reports the end of an indented code block
  inside a list item at its start column (`5:8-5:8` for one line,
  `9:8-12:0` for three, `12:8-13:8` for two); its `literal` is right.
  `crates/codeless-markdown/src/blocks.rs` (about line 301, `range`,
  `offsets`) makes the block's range from that position, so the range
  is one character, the item's range is clamped to it, and layout,
  `view.render` and selection draw the short range. `doc.text` of the
  whole file is right. A fenced block in a list item, and an indented
  block at the top level, are right.
* **The repair:** a fourth item of "Repairs of comrak's positions"
  (`crates/codeless-markdown/src/lib.rs`): an indented code block ends
  at the last non-blank character of the last line it covers, found
  from its start line and the number of lines of its `literal`; the
  enclosing item and list are not cut short by it. Code columns beyond
  the four of indent are code (CommonMark), so a line indented eight
  spaces under an item whose content starts at column 3 keeps one
  leading space.
* **Split roles:** none (block ranges of the markdown crate; layout's
  source mapping is not changed, the existing sanitising tests stand).
  **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] For `1. a\n\n        printf x; cat -v\n`, `doc.blocks` gives the
      code block a range from its first code character to the last
      non-blank character of the line, and the list item's range
      reaches it; `view.render` shows ` printf x; cat -v` in the box.
- [x] A three-line indented block in a list item, a two-line one, and
      one indented seven spaces, each cover all their lines.
- [x] Selecting the block (`sel.*` over its range) gives its whole
      code.
- [x] Property test (extends the markdown crate's range properties):
      for any generated list item with an indented code block of any
      number of lines, the block's range text, with each line's
      indent removed, equals the block's code.

## Execution notes

* **Files:** `crates/codeless-markdown/src/blocks.rs`, `lib.rs` (the
  repairs section), its tests; a `view.render` case in
  `crates/codeless-core/tests/` or `crates/codeless-tui/tests/`.
* **Depends on:** nothing.

## As built (2026-12-08)

* `code_reach` in `crates/codeless-markdown/src/blocks.rs` finds where
  an indented code block ends (the last non-blank character of its last
  line, from comrak's start line and the line count of its correct
  `literal`); `range` raises the end of the block, and of every
  container whose last leaf it is, to that. It only ever extends; the
  trimming and the clamp into the parent stay. A fifth item in the
  "Repairs of comrak's positions" section of `lib.rs`.
* comrak's wrong end shows only when something follows the block (a
  blank line and another item); at the end of the file the range was
  already right, so the one-line red test has a following item and the
  end-of-file case is kept as a regression test.
* Verified by the orchestrator: ci, clippy (both feature sets), red 1
  of 1.
