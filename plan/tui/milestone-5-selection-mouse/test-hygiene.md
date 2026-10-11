# The milestone's tests hold what the mutants run found loose

As a maintainer
I want the gaps the milestone-end mutants run and the agents found in
the tests closed
so that a later change that breaks this code fails a test, and a test
that passes alone also passes in the full suite.

## Refinement

* A cleanup, written and run by the orchestrator without asking
  (Andreas, 2026-10-11: cleanup stories need no asking). No behaviour
  changes.
* **`Source::line_of`** (`crates/codeless-tui/src/selection.rs`, added
  with the column cursor): tui 5's milestone-end `cargo mutants` (389
  mutants) left three survivors, all there: the guard `start <=
  range.end` replaced by `true`, and `next + 1` replaced by `next - 1`
  and `next * 1`. Unit tests pin each arm: a range in which a line
  starts, a range in which none does, a range at the end of the text,
  and the first line.
* **`crates/codeless-tui/tests/mouse_state.rs` is flaky**: its tests
  share one fixture path per (mouse, width), so a test rewrites a file
  another is reading; two failed once in a full run and passed 12 of
  12 alone (found by the cursor-select agent). Each test gets a file
  of its own, as the helpers in `mouse_common` give one.
* **`crates/codeless-tui/src/help.rs:96`** (`fit`, the `from_dir`
  line): a mutant `&&` to `||` survives. A test that fails under it,
  or simpler code.
* With no behaviour change there is no red step: `cargo xtask red
  --allow-none`.

## Acceptance criteria

- [x] `cargo mutants` on `selection.rs` (`Source::line_of`) and on
      `help.rs` (`fit`) leaves no survivor.
- [x] `mouse_state.rs` passes 50 times in a row with its tests run in
      parallel, and no two of its tests write the same path.
- [x] `cargo xtask ci` passes; no source file but `help.rs`, if the
      mutant there is removed by simpler code, changes.

## Execution notes

* **Crates:** codeless-tui (tests; `help.rs` at most).
* **Commands:** none.
* **Depends on:** —
* **Model:** sonnet.

## As built

* `Source::line_of`: three unit tests in `selection.rs` (a line starts
  in the range, its end included; none does; the end of the text).
  `cargo mutants` on it: 14 mutants, 14 caught.
* `mouse_state.rs`: `viewing` takes its file from
  `mouse_common::file`, a fresh directory per call. 0 failures in 50
  runs before the change and 0 in 50 after (the race did not show on
  a quiet machine).
* `help.rs` `fit`: the two conditions are `View::dir_shown()` already
  (`dir_current && focused(dir)`), so `fit` calls it; the mutant has
  nothing to change. A test for `||` was tried and cannot fail: with a
  directory in the area the mutant's extra `nav.back` and the help
  that follows leave the same history. `cargo mutants` on `fit`: 7
  mutants, 7 caught.
