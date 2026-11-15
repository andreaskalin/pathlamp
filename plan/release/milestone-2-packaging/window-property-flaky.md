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
