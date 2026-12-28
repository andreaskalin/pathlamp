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

## Acceptance criteria

- [ ] The test passes however long the thread that asks is held up before it types (shown once with a pause of a second there).
- [ ] So do the siblings that were found; they are named here.

## Execution notes

* **Crates:** pathlamp-tui, tests; perhaps a way in pathlamp-core to begin a job later, for tests only. No change of behaviour (`--allow-none`).
* **Points:** 1. **Model:** sonnet.
