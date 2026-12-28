# What is in a task is read with the task's own indent

As a reader of numbered task lists
I want a quote in any of the tasks to be read as in the first
so that its formulas and its code are what the author wrote.

## Refinement

* Found 2026-12-28 by the test writer of formula-under-a-box-in-a-quote. `containers` in pathlamp-markdown's `formulas.rs` takes the indent of a task from its list, which is that of the list's first item.
* So where a later item has a narrower marker, a quote in it is misread. `10. a`, `1. [ ] b`, a blank line, `   > $$`, `   > x`, `   > $$` gives a formula whose TeX is `> x` with a line ending before and
  `> ` after; with `c` before the `$$` there is no formula; and a `math` fence there shows `   > ` in its text. Without the box three such texts were tried, and are right.
* Not looked at: a code block that is not `math` in the same place, and later items with a wider marker.

## Acceptance criteria

- [ ] The three texts have the formula or the code that they have without the box, each leaf at its place to the byte.
- [ ] A property: an item of a list with a box has the formulas and code that it has without, whatever the markers of the items before it are.

## Execution notes

* **Crates:** pathlamp-markdown.
* **Depends on:** formula-under-a-box-in-a-quote.
* **Commands:** none new.
* **Points:** 2.
* **Split roles** (P100).
* **Model:** opus.
