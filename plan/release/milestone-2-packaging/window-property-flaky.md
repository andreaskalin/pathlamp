# The flaky window property test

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
* Optional, if it is small: `xtask red` keeps a failing test's output
  (or the regression files) when a test outside the expected set
  fails, so that the next flake leaves its case behind.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] The cause is named in "As built"; a failing case, if one was
      found, is kept as a regression case and passes.
- [ ] The property passes 20 runs in a row under load (beside a
      `cargo build` of another worktree).

## Execution notes

* **Crates:** codeless-tui (`window_tests/property.rs`, perhaps the
  view), perhaps xtask (`red.rs`).
* **Depends on:** scroll-skips-rows and cursor-line-of-row (both
  change the view this property checks).
* **Model:** sonnet.
