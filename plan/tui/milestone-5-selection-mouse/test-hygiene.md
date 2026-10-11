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

- [ ] `cargo mutants` on `selection.rs` (`Source::line_of`) and on
      `help.rs` (`fit`) leaves no survivor.
- [ ] `mouse_state.rs` passes 50 times in a row with its tests run in
      parallel, and no two of its tests write the same path.
- [ ] `cargo xtask ci` passes; no source file but `help.rs`, if the
      mutant there is removed by simpler code, changes.

## Execution notes

* **Crates:** codeless-tui (tests; `help.rs` at most).
* **Commands:** none.
* **Depends on:** —
* **Model:** sonnet.
