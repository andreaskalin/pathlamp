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

- [ ] The rows are the same as before the change: a property against the
      joined measure, over ASCII, tabs, marks, prepended marks and wide
      characters.
- [ ] The three cases above are within 10% of their times before
      0c4ec30e, measured in release and noted here.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After
  code-prepended-marks, which changes the same function.
* **Points:** 2. **Model:** sonnet.
