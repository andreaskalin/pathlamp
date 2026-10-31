# `view.info` without a cursor

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **From the backlog** (moved 2026-10-30: bugs are fixed before the
  release, Andreas). As it was written there:

**`view.info` without a cursor after `g / f enter`.** On 2026-10-30 `mouse_select_robust`'s property test
(`crates/codeless-tui/tests/mouse_select_robust.rs`) failed on `main`
and on tree-sitter-symbols' branch alike: `cursor()` in
`tests/mouse_common/mod.rs` unwraps a `view.info` result with no
`cursor`. proptest shrank it to `g`, `/`, `f`, `enter` (seed
`cc 17454a25c9f16e7b75098feb4f738e96ef6b9cf45ad6a88947c12cdf50332e6f`;
add it to the test's `.proptest-regressions` file). A `cargo
xtask ci` run on `main` the same day saved a third case that shrinks
to `ops = []` (seed
`cc bfcfe95879b356837f41d41f783011cc083dddb05d4627882d62cc9413973ae6`):
the first `cursor()` itself can fail, so it may be timing (the
document not yet shown) rather than a key. Find which view
`view.info` describes then, and whether the test or the command is
wrong. A bug story.

* Test first: a `red:` commit that shows the bug (or, for a flaky
  test, the failure made reliable or its rate before and after),
  then the fix. If the cause turns out to be other than described,
  say so in "As built".
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.

## As built

* The command was wrong, not the test, and not timing. `view.info`
  gave `cursor: null` for an open document with no layout lines,
  while its field says null is for no document open. `g / f enter`
  (vi) opens `results:search.tree` at once with 0 blocks while the
  search runs; an open empty markdown file did the same, an empty
  `.rs` file already gave 1.
* Fix: `view.info` answers `cursor_source_line()`, or 1 while a
  document is open (`crates/codeless-tui/src/view.rs`; the field's
  doc comment says so). `cursor_source_line()` itself is unchanged,
  since the status line, yank and motions use it. No contract change:
  `docs/command-signatures.md` only says "cursor".
* New `crates/codeless-tui/tests/view_info_cursor.rs` (empty markdown,
  empty source, empty results, no document); both seeds in
  `mouse_select_robust.proptest-regressions`.
* The `ops = []` seed is not this bug: with no ops `cursor()` is never
  called, so that run failed in its setup (writing and opening a temp
  file), probably the full disk of that day; it passes now.
* Not changed: `percent` of an empty document still differs by kind
  (0 for markdown, 100 for source). The mouse tests' `g /` searches
  the crate directory, so the property test's results depend on the
  repository's files.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1,
  the `mouse_select_robust` test binary 50 of 50 pinned to CPU 0.
