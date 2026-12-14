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

- [ ] `cargo test -p pathlamp-config` run alone passes, and the
      issues of a file with problems on several lines come in line
      order (a test with three misspelt keys on lines 5, 2 and 9 of
      one table, written so that a hash order would put them out of
      line order).
- [ ] `cargo xtask ci` passes.

## Execution notes

* **Crates:** pathlamp-config.
* **Points:** 1.
* **Model:** haiku.
