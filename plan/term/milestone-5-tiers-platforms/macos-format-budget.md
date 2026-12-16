# The formatting budget on the macOS runner

As a developer
I want `format_budget`'s bound to hold on the hosted macOS runner
so that a slower machine is not a red job.

## Refinement

* Found in GitHub run 49739070710 (2026-12-16), job `macos`; sorted in [notes](notes.md), "GitHub run 49739070710".
* `crates/pathlamp-tui/tests/format_budget.rs`
  `the_turns_of_formatting_an_indented_file_of_24_mib…` (line 132):
  437.7 ms to start formatting in debug against the 400 ms bound. The
  turn copies the text for the worker and finds the longest line (code
  6 notes: 107 ms debug here). Measure on the runner (a step printing
  the times); either make the turn cheaper or set the bound from the
  measurement as release 2's search-budget-on-runners did. Not a
  bound raised blindly.

## Acceptance criteria

- [ ] The test passes in the `macos` job five runs in a row, with the
      reason for the bound in the test's comment.

## Execution notes

* **Crates:** pathlamp-tui (tests or format.rs). **Points:** 2.
  **Model:** sonnet.
