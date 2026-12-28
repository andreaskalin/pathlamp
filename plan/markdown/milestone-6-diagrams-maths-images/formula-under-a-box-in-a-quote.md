# A formula under a task's box in a quote is a formula

As a reader of quoted task lists
I want a formula there to be known as one
so that it is drawn as it is anywhere else.

## Refinement

* Found 2026-12-28 by the test writer of text-beside-a-formula-has-its-row: in a quote, a task's box (`> - [ ]`) and then a `$$` block over three lines
  (`>   $$`, `>   x`, `>   $$`) gives text and not a formula. It is known without the quote, with text after the box, and as `$$x$$` on one line.
* **The cause is ours** (2026-12-28; comrak alone is right for every text tried): under a box the paragraph starts at the end of the box's line, and `Text::of` in `formulas.rs` takes the marks of the containers
  off every line but the first. So the first line of text is read as `>   $$`. `$$ x $$` on one line is lost in the same way. The mend: where a line ending is trimmed off the start, the first line is treated as the others.

## Acceptance criteria

- [ ] The text above has a formula, and so in a nested quote, a nested list and a list with numbers.
- [ ] The tests of paragraph_rooms that skip the case skip it no more.
- [ ] Every other text of the parser's properties has the formulas it had.

## Execution notes

* **Crates:** pathlamp-markdown.
* **Depends on:** text-beside-a-formula-has-its-row (its tests).
* **Commands:** none new.
* **Points:** 2.
* **Split roles** (P100).
* **Model:** opus.
