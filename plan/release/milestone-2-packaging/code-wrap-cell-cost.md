# Wrapping code measures plain cells without joining strings

As a reader of large source files and long code blocks
I want code to be laid out as fast as before cells were measured joined
so that opening and resizing stay quick.

## Refinement

* **Found 2026-12-23** by the opus review of 2026-12-22's merges; new, from
  code-wrap-joined-cluster (merge 0c4ec30e).
* `added` in `crates/pathlamp-layout/src/code.rs`, called by `wrap` for
  every cell, builds two strings and segments them into graphemes, plain
  ASCII included.
* Measured in release, before and after that merge: a 2 MiB fence of
  55-character lines 235 and 410 ms; one 2 MiB ASCII line 300 and 485 ms;
  one 2 MiB CJK line 100 and 175 ms.
* A cell that cannot join the one before it (printable ASCII after
  printable ASCII, at least) has the width it already carries. The
  paragraph wrapper is the model for which characters can join.

## Acceptance criteria

- [x] The rows are the same as before the change: a property against the
      joined measure, over ASCII, tabs, marks, prepended marks and wide
      characters.
- [x] The three cases above are within 10% of their times before
      0c4ec30e, measured in release and noted here.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After
  code-prepended-marks, which changes the same function.
* **Points:** 2. **Model:** sonnet.

## As built (2026-12-23)

* `wrap` in `crates/pathlamp-layout/src/code.rs` keeps the width a cell was
  collected with unless it joins what is before it on its row, or joined
  what is before it in the code line (`on_row`). Only then is it measured
  joined, as before. The end of the row is kept in one reused string.
* **Outside the story's crate:** `joins` in `pathlamp-text` now answers two
  characters of break class Other (printable ASCII, CJK ideographs) from
  the two alone, without a grapheme cursor. With a test for printable ASCII
  only, the CJK line stayed 15% slower than before 0c4ec30e; the cursor
  was all of that difference. `joins` gives the same answers.
* One agent, no split roles: speed only, no behaviour, so no red commit.
  A property in the test module of `code.rs` compares the rows with those
  of every cell measured joined; 600 000 random layouts of code gave the
  same hash as `main`.
* Release, layout of one fenced block at width 80, ms. Median of nine runs,
  each the median of nine layouts, the three binaries alternating; in
  brackets the lowest and highest run.

  | 2 MiB | before 0c4ec30e | `main` | now |
  |---|---|---|---|
  | fence of 55-character lines | 204 (199-216) | 385 (381-396) | 211 (208-230) |
  | one ASCII line | 251 (248-502) | 448 (438-508) | 231 (230-267) |
  | one CJK line | 100 (98-105) | 187 (184-190) | 95 (94-98) |

**Verified (orchestrator, 2026-12-23):** no red commits (speed only,
`xtask red --allow-none`); full `xtask ci` on the branch passed. The diff
was read by the orchestrator, `joins`' early answer against the character
table of `other` too.
