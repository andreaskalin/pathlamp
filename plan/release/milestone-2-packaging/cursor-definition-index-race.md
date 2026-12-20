# The definition test reads the message before the index is done

As a developer
I want the test of "there may be more definitions" not to race the index
so that a fast runner is not a red job.

## Refinement

* **Found 2026-12-19** in GitHub run 50495106883 on `main` (fb6b4a23),
  job `macos`: `crates/pathlamp-tui/tests/cursor_definition.rs`
  `a_definition_followed_before_the_project_is_indexed_says_there_may_be_more`
  (line 189): the status line said "indexed: no other definition".
* **Cause:** the test asked for `view.render` through the loop. That is
  one more turn, which takes in the end of the index job when it has
  come; the program is right to replace the message then.
* **Fix:** the test asks the session, without a turn.

## Acceptance criteria

- [x] With a scratch sleep before the render the test fails before the
      change and passes after.
- [x] `cursor_definition` passes in the `macos` job of the next CI run.

## Execution notes

* **Crates:** pathlamp-tui (tests only; `xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-19)

With a sleep of 400 ms before the render: 3 of 3 runs failed as on the
runner before, 3 of 3 passed after. The sleep is removed. A smaller
window is left: the turn that applies the key also takes in what is
queued when it ends, so an index done within that turn would still fail
the test.

Ticked 2026-12-20: passed in every Unix job, `macos` among them, of run
50602164190.
