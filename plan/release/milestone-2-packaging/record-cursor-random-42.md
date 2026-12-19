# The record view test does not look for 42 in the directory's name

As a developer
I want the test of a short record view to look at the document's rows
so that a random directory name is not a red job.

## Refinement

* **Found 2026-12-19** by reanchor-repeated-line (failed once, then passed
  60 times): `crates/pathlamp-tui/tests/record_cursor.rs`
  `motions_stop_at_the_last_record_line_drawn_in_a_short_area` asserts
  that `42` is not on the screen. The breadcrumbs and the status line show
  the test's temporary directory, whose random name held `42`.
* **Fix:** the assertion looks at the rows between them.

## Acceptance criteria

- [x] The test looks at the document's rows only, and still fails when the
      record's third line is drawn.

## Execution notes

* **Crates:** pathlamp-tui (tests only; `xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-19)

The assertion leaves out the first and the last row. With an area one
row higher, where `age  │ 42` is drawn, it fails.
