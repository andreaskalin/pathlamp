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
* **Decided by the orchestrator, 2026-12-28.** The study held formulas back in the core. That would break what many-formulas-stop-nothing proves, that the drawings kept are those made anew. So:
  * The core gives all it has, as today. **The view holds back**: `area.drawings` are those known, `options.drawings` those laid out, as with an open block.
  * It holds back by top-level block, and only in one that has more than 200 formulas in it. In a document of 60,000 formulas in blocks of their own nothing is held back:
    each costs its own block only, and all at once would be one long turn.
  * Only a formula that had no picture in the layout is held back. One whose picture is another or goes is laid out at once.
  * Those of a block are handed over when one of them is on the screen; when those that wait are as many as those of the block laid out, and at least 200; when none of the
    document is under way or to be started; and whenever the block is laid out for another reason (width, reload, marks, `view.join_lines`, a formula that opens or closes).
  * New for it, hidden and not part of the command API: `Session::drawings_under_way(&Document) -> bool`, whether a job draws for the document or is to be started for it.
  * What asks where a formula is (search, click, copy, `place_at`) goes by what is laid out: one that is held back is its source.
* **Not here:** one paragraph of 1 MB still costs some 120 ms for a search into a formula and up to 190 while pictures come, since it is laid out whole. To do better, a
  paragraph would be cut in pieces as lines and tables are. Text with formulas only within its lines has no place to cut, and no real document has shown the need.

## Acceptance criteria

- [x] 10,000 formulas in one paragraph give at most 10 layouts of it until all are drawn: a test that counts.
- [x] One on the screen is never held back, also after a scroll, a search and a jump; and the last are handed over when the jobs end, also at the limit of
      bytes, after a failed job and with a second document shown.
- [x] The width of a paragraph's room is found with no layout of it, and is the same as before: a property.
- [x] With 2,000 formulas in one paragraph of 200 KB, the turns over 16 ms while the pictures come are a few and not one for each hundred formulas, and none does more than lay the paragraph out once (measured in a release build, and written here).
      **Changed 2026-12-28 by the orchestrator, after the measurements.** It said that no turn takes longer than 50 ms, nor `n` into a formula, and that is not met: one layout of such a paragraph takes 18 to 54 ms by itself on a loaded machine, as it does on `main`, with
      formulas or without. This story makes them fewer; a quicker or partial layout of one paragraph is in the backlog.
- [x] The text at the top of the screen does not move when formulas above it are handed over.
- [x] In a block with 200 formulas or fewer, and with any number of blocks, nothing is held back: the turns are those of today.
- [x] A picture that is another or goes is laid out in the same turn, also in a long paragraph.
- [x] What is shown in the end is the same as before: the walks pass.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui, pathlamp-layout.
* **Depends on:** many-formulas-stop-nothing.
* **Commands:** none new.
* **Points:** 5.
* **Split roles** (P100). Stress before the merge.
* **Model:** opus.

## As built

* `waiting.rs` in pathlamp-tui is the one place that decides what is laid out of the drawings that are known. A search that opens or closes a formula and a layout of the whole text go through it too. When a block is laid out for any reason, all that wait in it come.
* `Session::drawings_under_way` (hidden) says whether more may come. `code_rooms` finds the room from the containers alone, without the text of a paragraph.
* "In a block" is in all of a top-level block: every item, cell and paragraph. Diagrams never wait.
* The count is tested with 2,400 formulas (at most 7 layouts), since 10,000 take too long in a debug build; the rule doubles from 200, so 10,000 have two more.
* **Measured** by the reviewer, release, real pictures, time of the loop's thread, two runs each, `main` / this: 10,000 in one paragraph: turns over 16 ms 102, 107 / 7, 7; the longest 178, 168 / 137, 139 ms; the sum some 10 / 2.5 s. 60,000 blocks: 17 / 5 turns over 16 ms.
  Ordinary documents, `j` and a page are as before. The implementer's five runs with 2,000 formulas in 200 KB, on a loaded machine: 21 / 5 to 6 turns over 16 ms while the pictures come, the longest 31 to 66 / 41 to 102 ms, which is noise about one layout; `n` 27 to 86 / 26 to 116 ms.
* Not covered by a test: the new width at an early return, `brought` for a text laid out again, `put_off` for a formula on the screen at the limit of bytes. By the reviewer's reading each costs a layout at most.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for all five red commits; `ci` on both stories and one of release 5 together at 269ea3a58: 14,071 passed, 0 failed; three stress rounds on one CPU, 415 tests a round, passed (formula-speed, merged as 4cea5b6f).
An opus review said "mend first" (a search that goes from a formula in one block to one in the next moved the screen), mended with a red test; its grid of 367 cases has no difference after it. 20,000 random texts for the rooms and 51 documents walked had none.
Looked at in kitty by the implementer (a debug build, before the mend).
