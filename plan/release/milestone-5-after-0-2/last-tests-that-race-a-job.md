# The last tests known to race a job hold it

As a maintainer
I want every test that looks at a running job to hold it
so that a red run on a slow machine means a fault.

## Refinement

* **Found 2026-12-28** by asked-before-it-is-indexed, which mended seven, by a pause in the asking thread after each job is started. Left:
  * `the_frame_the_gutter_and_prose_keep_their_styles` in `crates/pathlamp-tui/tests/token_colours.rs`: `hold_highlighting` before the viewer is made, as its neighbour has it
    now; the gate opens before `settle()`.
  * `a_cancelled_search_publishes_no_more_progress_…` in `crates/pathlamp-core/tests/search_budget.rs`: needs the job of `search.tree` unfinished after its first progress. There is no
    `hold_…` for that job: add one, in the manner of `hold_indexing`.
  * In `crates/pathlamp-core/src/searcher.rs`, `an_answer_waited_for_without_a_limit_does_not_wake_the_loop` and `without_a_thread_a_question_is_answered_as_failed`: they take it that the
    asker waits already when the worker ends. Judged by reading only.
* The unit tests of pathlamp-tui were not gone through with the pause, and pathlamp's own were only read. A job slower than the pause (250 ms) hides a race too.

## Acceptance criteria

- [x] Each of the four passes with a pause of three seconds after its job is started, and the assertions are as strict as before.
- [x] The unit tests of pathlamp-tui were run once with the pause; what fails and needs its job unfinished is mended or named here.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui; tests, and one hidden hold function (`--allow-none`).
* **Points:** 1. **Model:** sonnet.

**Verified 2026-12-28:** each of the four fails with a pause of three seconds before the mend and passes after it (`Session::hold_tree_search` is new and hidden). The unit tests of pathlamp-tui were run once with a pause of 500 ms: 360 passed, nothing to mend;
11 slow random tests were left out of that. One more was found by a red run and mended: `sym_list_project.rs` took an index that had ended for one never started. Full `ci` of the three joined (a5b6af5a): passed, 13,648 tests.
