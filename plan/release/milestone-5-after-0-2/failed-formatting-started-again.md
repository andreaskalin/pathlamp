# A formatting job that failed is never started again by itself

As a reader of a large JSON file whose formatting failed or was cancelled
I want the viewer to leave it at that
so that it does not work for nothing, and its tests tell the truth.

## Refinement

* **Found 2026-12-29**: `closing_and_opening_the_file_starts_one_more` and `a_reload_of_a_changed_file_starts_one_more`
  (`crates/pathlamp-tui/tests/status_formatting_retry.rs`) each failed once, in two agents' runs on a loaded machine:
  "Fail, auto false: before", two jobs where one was started.
* **Cause (read, not yet shown by a test):** `refresh` in `crates/pathlamp-tui/src/format.rs` asks `format_ended`, and
  then `format`. Each collects the ended jobs. A job that fails or is cancelled between the two is, for the second, gone
  (`Formats::known` in `crates/pathlamp-core/src/format.rs`), and it starts a new one.
* **Settled:** the two questions become one, asked once with one look at the jobs, which never starts a job: made, still
  running, or ended without a plan. `follow_auto` is looked at for the same.

## Acceptance criteria

- [x] A job that ends without a plan at any moment of a turn is not followed by another: shown by a test that lets it
      end between the two questions of today, without a sleep, red before the mend.
- [x] What starts a new one today (a reload, a new opening, another option, `=`) still does.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. One implementer, test-first, and a fresh reviewer (P129).
* **Points:** 1. **Model:** sonnet.

## Verified

Merged 2026-12-29 (732364e9d). Red proven: df53ddce (2 tests; `follow_auto` had the race too). One look at the jobs, which starts none (`Session::look_at_format`). The race had failed four test runs of 2026-12-29; `status_formatting_retry` passes 20 of 20. Full `ci`: 14,240 passed, 0 failed.
