# Property tests that fail once in a red run

As a maintainer
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **Found 2026-11-15** by the orchestrator, in `cargo xtask red` over
  windows-open-executables' red commit (`ac94145`). That commit changes
  only codeless-platform and codeless-core, yet
  `crates/codeless-tui/src/window_tests/property.rs`
  `cursor_and_selection_steps_land_where_the_whole_document_view_lands`
  failed with the commit's expected failures. Five reruns on the
  merged code passed (about 4 s each). Another agent's build was
  running beside it.
* **The counterexample is lost.** `xtask red` checks each commit out
  in a temporary worktree and removes it afterwards, and with it the
  `proptest-regressions` file that proptest wrote. Its log lists the
  failing test names only, not their output. So it is not known
  whether this is a real case the property found by chance (a bug in
  the windowed view, or in its frozen oracle `window_tests/oracle`)
  or a failure from timing or load.
* First, make the failure findable: run the property with many more
  cases (`PROPTEST_CASES`) until it fails, and keep the case. Then fix
  what it shows (code or test), and say the cause in "As built". If it
  never fails in, say, 50 000 cases, check timing instead (the test
  writes a temporary file, and `super::copied()` touches the
  clipboard slot).
* **A second one, the same day.** `cargo xtask red` over
  editor-fallback's red commit (`17bc994`, codeless-platform and
  codeless-core only) also failed
  `crates/codeless-layout/tests/source_wrap.rs`
  `every_byte_of_a_wrapped_line_is_on_exactly_one_row_and_the_map_round_trips`:
  layout's source mapping, so a real case there is a bug in a hard-rule
  area. Its case is lost the same way. Both runs had another worktree
  building beside them. proptest seeds each run afresh, so a rare real
  case shows up now and then; a timing cause is less likely for a pure
  layout test.
* `xtask red` keeps what a failing test printed, and the
  `proptest-regressions` files its run wrote, before it removes its
  worktree (copied under `target/`, and named in its output), so that
  the next such failure leaves its case behind. This part comes first.
* If source_wrap's case is real, the fix touches layout's source
  mapping: split roles (one agent writes the failing test, a second
  fixes it).
* **Split roles:** only for a fix in the source mapping (above). **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] `xtask red` keeps a failing test's output and regression files.
- [ ] For both properties, the cause is named in "As built"; a failing
      case, if one was found, is kept as a regression case and passes.
- [ ] Each property passes 20 runs in a row under load (beside a
      `cargo build` of another worktree).

## Execution notes

* **Crates:** xtask (`red.rs`), codeless-tui (`window_tests/property.rs`,
  perhaps the view), codeless-layout (`tests/source_wrap.rs`, perhaps
  the source mapping).
* **Depends on:** scroll-skips-rows and cursor-line-of-row (both
  change the view this property checks).
* **Model:** sonnet.

## As built

* **`xtask red` keeps the evidence.** When a red commit's test run
  fails, `xtask red` writes the run's output (stdout, then stderr) to
  `target/xtask-red-evidence/<short sha>/output.txt`, and copies the
  new or changed `proptest-regressions` files from its temporary
  worktree there, with their paths, and prints the directory. (Not
  under `target/xtask-red/`, which is the worktree itself.) Test:
  `xtask/tests/red.rs`
  `a_failing_tests_output_and_regression_files_are_kept_and_named`.
* **The window property was not flaky; it found a real, rare case.**
  `cursor_and_selection_steps_land_where_the_whole_document_view_lands`
  failed after 925 cases in a 3 000-case run, and the case is
  deterministic: a long document, `view.cursor line=518 col=21` (the
  second row of a wrapped line, width 20), `mark.set`, a scroll,
  `mark.jump`. The windowed view's `view.cursor` has `index` 518, the
  oracle's 517. Cause: the oracle is frozen from before wrapping and
  `back_to_the_row`, and its `follow` puts the cursor on the first row
  of the line (`show_line`); the view puts it on the row that holds the
  place (`show_place`, kept since markdown/m5). The view is right. The
  oracle got `show_place` for the whole layout, in the same way as the
  earlier scroll-walk change (`10ca8686`): the oracle is the reference
  for windowing, not for where a jump lands. The property is not
  weakened. Kept as a plain test
  (`jumps.rs` `mark_jump_to_a_wrapped_lines_second_row_leaves_the_cursor_index_as_before`)
  and as a line in `proptest-regressions/window_tests/property.txt`.
  After the fix: 15 000 further cases (6 processes of 2 500, beside a
  `cargo mutants` run) without a failure, and 20 default runs in a
  row passed. Timing and shared state were not the cause (the
  clipboard slot is thread-local, the client's clock is virtual). The
  red run's failure was most likely this case, found by chance.
* **The layout property found a real case too, not fixed here
  (split roles).**
  `every_byte_of_a_wrapped_line_is_on_exactly_one_row_and_the_map_round_trips`
  fails on about one run in a few thousand cases, always shrinking to
  `t = "\u{301}\t", w = 1, tab_width = 2`: row 0 holds only the
  zero-width mark; the tab (2 wide, wider than the row) goes to the next
  row, where `hard_wrap_items` splits it into two 1-wide pieces. The
  property's "a row ends only where the next grapheme would not fit"
  checks the first piece's width (1) and finds room (0 + 1 <= 1). The
  wrapper decided on the whole tab's width (2 > 1). So either the code
  should keep the mark and the first tab piece on one row (a row of
  zero-width units only counts as empty), or the property should take the
  tab's unsplit width. Not decided here. The case is saved in
  `crates/codeless-layout/tests/source_wrap.proptest-regressions` as a
  `red:` commit. Not run 20 times: it fails until that is settled.
* **A row of only zero-width marks counts as empty when hard-wrapping.**
  `hard_wrap_items` (`crates/codeless-layout/src/wrap.rs`) no longer
  starts a new row before a unit that does not fit when the row holds
  only zero-width units; a unit wider than the row (a tab) is split
  starting on that row, as on an empty one. Regression case in
  `crates/codeless-layout/tests/source_wrap.proptest-regressions`.
