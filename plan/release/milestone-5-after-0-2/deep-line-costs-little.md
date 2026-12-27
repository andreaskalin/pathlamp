# A line of very many quote and list marks costs little and loses nothing

As a reader of files that others wrote
I want a file with an absurdly nested line to open like any other
so that a small file cannot fill my memory.

## Refinement

* Found on 2026-12-27 while two mends for the patch 0.2.1 were measured. On `main`
  (comrak 1.4) 100 kB of `> - ` repeated on one line takes 1,010 MB in `pathlamp
  render`, 20 kB 216 MB: some 10 kB for each byte, whatever the width. A line of only
  `>` or `> ` is no trouble there. In 0.2.0 both are, and time grows with the square.
* Text that is nested more than 100 blocks deep is lost today (`MAX_DEPTH`).
* The patch 0.2.1 has a limit for this: 16 marks on a line, where two columns of indent count as
  one, so a list indented by four columns or tabs stops at level 8.
* **Settled for `main`** (the orchestrator, 2026-12-27, before the tests; contract in
  `docs/architecture.md`, the document model): `main` shows such a list 24 levels deep today and is to go
  on so. Its cost is in the marks that are written on one line: 100 kB of `- ` take 598 MB, of `> - `
  1,011 MB, while a list that goes in by its indent has lines as long as it is deep. So there are two limits:
  * at most 16 marks on a line, whatever the indent;
  * at most 48 levels for a line, its marks and one for each two columns of indent before them. A level of
    a list is two blocks, so these are at most 96: below `MAX_DEPTH`, past which text is lost today, and
    below the 100 past which comrak takes no mark. (64 at first: the test writer found that it is too many.)
  How the numbers were chosen: 16 was measured for the patch (with 32, files of 1 MB ran out of 8 GB at 40 to 80
  columns, with 16 none did). 48 is reckoned, not measured: the most levels that stay under the 100 blocks. Real files
  are far below both: 1,883 markdown files of crates have at most 6 marks on a line, and at most 8 columns of indent
  before one.
  The first mark past either is text, and all after it. The steps in which a line is read are in the head of
  the patch's `nesting_limit.rs` (branch `patch-021-markdown`); its step 4 is the one that changes. No
  notice.
* **In the layout:** text has at least 8 columns, or half of the width if that is less; the bars and indents of
  the outermost blocks are left out where there is no room, on every row of the block alike. Ordinary
  documents are drawn as today at every width from 20 up.
* Bring the patch's tests over by hand (`nesting_limit*.rs`, `nesting_below_limit.rs`,
  `nesting_cost_budget.rs`, `nesting_shown.rs`) and change what the rule changes. `limit.rs` there has the
  mend; its other half, the missing cells of tables, is not for `main`, whose comrak has that limit.

Traps:

* `Ctx` reads its text through stand-ins already: for `\|` (`paired`), for the white space of labels
  (`labels.rs`), and the images of formulas are drawn into it. One more kind must not take a character that
  another has, and formulas must see the mark that is written. A formula may begin before and end after
  the first mark past the limit, over lines.
* The source view (`=`), copying, search and links go by places: nothing may move.

## Acceptance criteria

- [x] Both limits at the limit and one past it, for every kind of mark, alone and mixed, with tabs, in the
      first line, after a byte order mark and front matter, with LF, CRLF and CR.
- [x] A list 24 levels deep by four columns or tabs, and 48 by two, is as today.
- [x] Property: every word of the text is shown, and its place is right, whatever the marks before it.
- [x] Property: a document with no line past a limit is the document of today, formulas, labels and tables
      included.
- [x] `pathlamp render` of 100 kB of `> - `, `- `, `1. `, `>- 1. ` and of short lines of two words at and past the limits takes
      less than 100 MB more than an ordinary file of that size, at widths 20, 30 and 80; time and memory
      grow with the text.
- [x] Layout: text in 16 and in 48 levels has its 8 columns at widths 20, 30 and 80, and half at 10; code,
      tables, formulas and drawings in them too. Documents whose blocks draw at most 12 cells before the
      text are drawn as today from 20 columns up.
- [x] Search, a click, copying and `=` find and take the right text in such a line.

## Execution notes

* **Crates:** pathlamp-markdown, pathlamp-layout.
* **Depends on:** the patch, formulas-in-the-model and parser-panic-ends-nothing, which change the
  same module.
* **Split roles** (P100). **Points:** 3. **Model:** opus.

## As built

* `limit.rs` in pathlamp-markdown goes over the start of each line once and hides the last byte of the first mark past a
  limit from comrak, by a stand-in as long. `stand_ins.rs` has these and those of the labels, and puts them
  back. A text that has every candidate itself is one block of code, with all of it.
* The builder of pathlamp-layout decides, when a block is entered, how many of the outermost bars and indents are left out;
  drawing and measuring ask it. The box of a task is always drawn.
* 100 kB of `> - ` take 44 MB in `render` (1,011 before), of `- ` 44 (598); 1 MB of `> - ` some 240 to 405 MB.
* Left: text past the limit can become a link definition; a formula right behind a hidden `>` in an open `<!X` is
  plain text (3 of 661,000 random texts); rows behind 48 levels of a list cost some 4 kB for each byte, as before
  (rows-share-their-prefixes).

**Verified** 2026-12-27 by the orchestrator: the diff read; `red` 9 of 9; an opus review ("merge"): 5.6 million random texts
below the limits and 3,664 files as before, no word lost and no place wrong in 1.3 million past them, at most 96 blocks in
comrak's tree, 43 kinds of hostile files of 1 MB; the full `ci` of the branch it was joined in.
