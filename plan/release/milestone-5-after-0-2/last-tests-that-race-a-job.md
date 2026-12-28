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

- [ ] Each of the four passes with a pause of three seconds after its job is started, and the assertions are as strict as before.
- [ ] The unit tests of pathlamp-tui were run once with the pause; what fails and needs its job unfinished is mended or named here.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui; tests, and one hidden hold function (`--allow-none`).
* **Points:** 1. **Model:** sonnet.
