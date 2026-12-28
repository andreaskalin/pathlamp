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

- [x] The three texts have the formula or the code that they have without the box, each leaf at its place to the byte.
- [x] A property: an item of a list with a box has the formulas and code that it has without, whatever the markers of the items before it are.

## Execution notes

* **Crates:** pathlamp-markdown.
* **Depends on:** formula-under-a-box-in-a-quote.
* **Commands:** none new.
* **Points:** 2.
* **Split roles** (P100).
* **Model:** opus.

## As built

* `task_indent` in `formulas.rs` works the columns out of the task's own line, as comrak counts them, once for each task; also for a box after a definition. A property compares it with what comrak has for the same item without a box.
* The fault went further than first seen: with a wider marker than the first item's (`9.`, then `10. [ ]`) each line of a `math` fence had a blank too many, in no quote too. Other code was right.
* In this branch as well: a NUL among the marks before a line of a `math` fence is no longer shown with the mark in the fence's text.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for both red commits; full `ci` together with four stories of release 5 at a8808e36: 13,931 passed, 0 failed (run by the session of release 5, merged as 1273c877). No stress run: no thread, timeout or job order changes.
An opus review of both stories said "merge": 1.3 million random texts, their whole models compared with `main`, 60 hostile texts of 200 kB, 17 shapes at two sizes, 12 wrong changes to the code, of which one that mattered was not caught and has a test now.
