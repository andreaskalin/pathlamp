# A config file's problems are reported in line order

As a reader with a mistake in `config.toml`
I want the messages about my file in the order of its lines
so that the first message is the first problem, on every build.

## Refinement

* **Found 2026-12-14** by code 6's view-format-command agent, and
  reproduced on `main`: `cargo test -p pathlamp-config --test toml`
  run alone fails
  `a_misspelt_option_is_reported_with_its_line_and_the_one_meant`
  (`crates/pathlamp-config/tests/toml.rs`, line 73): the issue of line
  4 comes before the one of line 2. Under `cargo xtask ci` the
  workspace build passes, so the order depends on cargo's feature
  unification: `Options::apply_toml` (`crates/pathlamp-config/src/file.rs`)
  walks the parsed table (`for (key, value) in table`), whose order is
  file order only when a crate elsewhere in the workspace turns on
  `toml`'s (or `serde_json`'s) order-preserving feature.
* The fix: the issues are sorted by line (stable, so issues of one
  line keep their order) before `apply_toml` returns them, or the
  table is walked in a defined order. A published `pathlamp-config`
  built on its own must behave as the workspace build does.

## Acceptance criteria

- [x] `cargo test -p pathlamp-config` run alone passes, and the
      issues of a file with problems on several lines come in line
      order (a test with three misspelt keys on lines 5, 2 and 9 of
      one table, written so that a hash order would put them out of
      line order).
- [x] `cargo xtask ci` passes.

## Execution notes

* **Crates:** pathlamp-config.
* **Points:** 1.
* **Model:** haiku.

## As built

* **Cause:** `Options::apply_toml` in `crates/pathlamp-config/src/file.rs`
  pushed its issues in the order `apply_table` walked the parsed table.
  That order is alphabetical, not file order, unless `toml`'s
  order-preserving feature is on somewhere in the workspace.
* **Fix:** `apply_toml` sorts the issues by line before returning them
  (`sort_by_key`, which is stable, so issues of one line keep their
  order).
* **Test:** `a_file_with_problems_on_several_lines_reports_them_in_line_order`
  in `crates/pathlamp-config/tests/toml.rs`. It has three unknown keys on
  lines 2, 5 and 9 of the `[search]` table; the alphabetical walk gives
  5, 2, 9, so the test fails without the fix.

**Red, checked by the orchestrator (2026-12-14):** `cargo xtask red`
builds the workspace, where the order-preserving feature is on, so it
finds the red commit passing ("0 of 1"). Checked out alone instead:
at 031d5322 `cargo test -p pathlamp-config --test toml` fails both
order tests; after the fix the crate's tests pass alone.
