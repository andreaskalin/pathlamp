# A long paragraph is laid out a few times, not a hundred

As a reader of a text whose paragraphs have thousands of formulas
I want them to come without the viewer stopping again and again
so that I can read on while they do.

## Refinement

* Split from many-formulas-stop-nothing on 2026-12-28, which has the measurements' setting.
* **While the pictures come**, a paragraph of 1 MB with 10,000 formulas is laid out whole 101 times, each time for some 100 new formulas: 141 ms a
  turn, 14 s in all. Tried: the formulas off the screen are handed to the layout only when they are as many as those it has already (at least 200), or are
  the last. Those on the screen come at once. Then it is 8 layouts and 1.8 s, and the longest turn is still 180 to 190 ms.
* **At the start** a paragraph is laid out once more only to learn how wide its room is (`code_rooms`), 30 % of its first frame. Tried: the
  width is known without that; the first frame of 1 MB takes 381 ms in place of 490.
* Text above and below the screen changes its height later and in larger steps; the place on the screen is held as today. A `j` onto a formula that was not yet
  handed over costs one layout.
* **Not here:** one paragraph of 1 MB still costs some 120 ms for a search into a formula and up to 190 while pictures come, since it is laid out whole. To do better, a
  paragraph would be cut in pieces as lines and tables are. Text with formulas only within its lines has no place to cut, and no real document has shown the need.

## Acceptance criteria

- [ ] 10,000 formulas in one paragraph give at most 10 layouts of it until all are drawn: a test that counts.
- [ ] One on the screen is never held back, also after a scroll, a search and a jump; and the last are handed over when the jobs end, also at the limit of
      bytes, after a failed job and with a second document shown.
- [ ] The width of a paragraph's room is found with no layout of it, and is the same as before: a property.
- [ ] With 2,000 formulas in one paragraph of 200 KB no turn takes longer than 50 ms, and nor does `n` into one of them (measured in a release build, and written here).
- [ ] The text at the top of the screen does not move when formulas above it are handed over.
- [ ] What is shown in the end is the same as before: the walks pass.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui, pathlamp-layout.
* **Depends on:** many-formulas-stop-nothing.
* **Commands:** none new.
* **Points:** 5.
* **Split roles** (P100). Stress before the merge.
* **Model:** opus.
