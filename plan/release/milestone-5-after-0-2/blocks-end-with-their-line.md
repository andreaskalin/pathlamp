# The code of an unclosed fence in a list is shown

As a reader of what an agent wrote, perhaps cut off in the middle
I want to see all the text of the file
so that I do not believe that a code block is empty when it is not.

## Refinement

* **Found 2026-12-26** by the opus review of the merges from inline-places-parser to
  cells-without-leading-pipe. Older than those; 0.2.0 has it, seen with `pathlamp render`.
* **An unclosed fence** in a list item or a footnote, then a blank line, then the end of the file
  or anything that ends the item: the block's range is one backtick, the item and the list end
  there too, and an empty frame is drawn. `"- ```\n  a\n  b\n\n"` gives 2..3, and without the
  last blank line it is right (2..13). `Ctx::code_reach` in
  `crates/pathlamp-markdown/src/blocks.rs` mends comrak's end for indented code only.
* **A rule** (`---`) in a quote, an item or a footnote has a range that is cut or empty when a
  blank line or more follows: `"> ---\n\nx"` gives 2..3 for 2..5; `"- a\n\n  ---\n\nx"` 7..8 for
  7..10, item and list with it; `"a[^n]\n\n[^n]: ***\n\nx"` puts the rule at 10..10 and ends the
  footnote at 10, for 13..16 and 16. It is drawn right.
* Probably one mend for both: a block ends with its line, and the blocks that end with it reach
  as far, as `end_table` does.
* The properties never check where a block ends on its line.

## Acceptance criteria

- [ ] All the code of an unclosed fence in a list item, a footnote and their nestings with quotes
      is shown, with the source it has when no blank line follows.
- [ ] The examples of rules above have the ranges named, and so do the blocks around them.
- [ ] A property over random nested blocks, LF and CRLF: only blanks follow a block's end on its
      line, but for the kinds the test names with the reason; a parent holds its children.

## Execution notes

* **Crates:** pathlamp-markdown; one test of what is drawn. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
