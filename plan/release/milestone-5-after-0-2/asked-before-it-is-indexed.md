# The test of a definition asked for early does not race the index

As a maintainer
I want the test to hold the index back
so that it does not fail on a slow machine for no fault of the program.

## Refinement

* **Found 2026-12-27** on a slow Intel Mac of GitHub's, once:
  `a_definition_followed_before_the_project_is_indexed_says_there_may_be_more` in `crates/pathlamp-tui/tests/cursor_definition.rs` got
  "indexed: no other definition". That answer was right: the project has a few lines, and its index was finished before the test
  typed `g d`. The test holds nothing back.
* The fault is in the test, not in the program. No longer wait, no larger project and no second try: they only make it rarer. The test needs
  a state in which the index cannot have finished.
* Look for siblings: other tests of `sym.*`, `search.*` and of the message line that ask something "before" a job is done.
* **Settled 2026-12-28:** a hidden `Session::hold_indexing(hook)` in pathlamp-core, called on the worker before `sym.index` reads its first file, as `hold_search`,
  `hold_outlining` and the six others are for their jobs. The test holds the index at a gate and opens it when it has looked at the message line.
  The tests that order things by the loop's channel (`list_fill_common`, `reask_after_indexing.rs`) are right as they are; the siblings to look for turn the loop
  between asking and looking.

## Acceptance criteria

- [x] The test passes however long the thread that asks is held up between starting the index, which `g d` itself does, and looking at the message line (shown once with a pause
      right after the job is spawned; a pause before typing changes nothing, 2026-12-28).
- [x] So do the siblings that were found; they are named here.

## Execution notes

* **Crates:** pathlamp-tui, tests; `hold_indexing` in pathlamp-core, for tests only. No change of behaviour (`--allow-none`).
* **Points:** 1. **Model:** sonnet.

**Verified 2026-12-28:** `hold_indexing`. With a pause of a second after the job is started the old test fails with "indexed: no other definition", the mended one passes. Siblings mended, each shown the same way:
`closing_a_document_cancels_its_running_job` (git_marks.rs), `guard_the_change_marks_that_fail_say_nothing` (failed_job_guard.rs), two in list_cursor.rs, `the_list_grows_while_the_walk_runs_without_a_key`
(file_finder.rs) and `the_first_frame_is_uncoloured_…` (token_colours.rs). The rest is last-tests-that-race-a-job. `ci` at ddfd6917: passed, 13,501 tests, four stories together.
