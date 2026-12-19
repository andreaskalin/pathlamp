# The tmux record test allows for a marker that forms again

As a developer
I want the random test of broken tmux records to leave out records that
are whole
so that a rare input is not a red job.

## Refinement

* **Found 2026-12-19** by `ci --affected` of reanchor-twin-below:
  `crates/pathlamp-ext/tests/panes_tmux.rs`
  `a_record_with_one_field_more_or_less_makes_the_whole_output_unreadable`.
  The test takes one field marker out of the output. With `~` before it
  and the rest of a marker after it the two join into a new marker: the
  record has all its fields and is rightly read. The program is right; text
  in a pane cannot take a marker out of tmux's output.

## Acceptance criteria

- [x] The saved case passes, and the test still runs on random records
      with a field less or more.

## Execution notes

* **Crates:** pathlamp-ext (tests only; `xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-19)

The test leaves out a record where the number of markers did not fall by
one. The case found is kept in `panes_tmux.proptest-regressions`.
