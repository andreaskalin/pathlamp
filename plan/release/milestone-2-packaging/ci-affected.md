# The story check runs the tests of the crates a branch affects

As the orchestrator
I want `cargo xtask ci --affected <range>` to run the tests of the
crates a branch changes and of the crates that depend on them
so that a story touching one leaf crate is checked in minutes, while
the full suite still guards `main`.

## Refinement

* **Found 2026-12-15** measuring where the time goes (proposal 4,
  adopted by Andreas). The full suite runs about 8 minutes on a quiet
  machine and much longer under load; it ran up to six times for one
  story (long-line-layout-cost).
* The affected set: the crates with a changed file in the range, and
  every workspace crate that depends on one of them (reverse
  dependencies, from `cargo metadata`). A change to `Cargo.lock`, the
  workspace `Cargo.toml`, `xtask` or a crate most of the workspace
  depends on (`pathlamp-text`, `pathlamp-model`, `pathlamp-layout`)
  runs everything. fmt, clippy, the docs check and the other ci steps
  run as today.
* The full suite still runs on `main` before each push and in the
  GitHub daily run; `--affected` is for story branches only.
* **Adjust before dispatch** against `xtask/src/main.rs` (`ci`) and
  `xtask/src/runner.rs`.

## Adjusted (2026-12-15)

Against `xtask/src/main.rs` (`ci`, `test`) and `xtask/src/runner.rs`:

* `runner::test_workspace` already takes a package filter `only` (added
  by red-touched-crates); the mapping from changed files to packages
  (`Package`, `packages_in`, `touched_packages`, `workspace_packages`
  from `xtask/src/red.rs`) is reused: it moves to a shared module
  `xtask/src/workspace.rs`. The new `xtask/src/affected.rs` adds the
  reverse dependencies (from the `dependencies` of `cargo metadata
  --no-deps`, restricted to workspace packages, dev dependencies
  included) and the rule below.
* The test step builds (`cargo test -p ... --no-run`), runs the
  doc tests (`--doc -p ...`, only for packages with a library) and
  runs the executables of the affected packages only. All other ci
  steps stay as they are.
* The range `a..b` is diffed as `a...b` (from the merge base), so that
  what `main` gained meanwhile does not count.
* **Runs everything** when the range changes: `Cargo.lock`, the root
  `Cargo.toml`, `rust-toolchain.toml`, anything under `xtask/`,
  `.cargo/`, `fixtures/` or `scripts/` (tests read those from outside
  any crate), or a crate whose transitive dependents are more than
  half of the other workspace crates. Today (25 packages, so more than
  12 dependents) that is `pathlamp-text` (16) and `pathlamp-model`
  (13). `pathlamp-layout`, which the story named, has 4 dependents and
  does not qualify; `pathlamp-platform` has 8 and does not.
* Files of no crate (`docs/`, `plan/`, markdown) run no tests.

## Acceptance criteria

- [x] `cargo xtask ci --affected main..<branch>` runs the test binaries
      of the affected crates only, and says which crates and why.
- [x] A change to a widely used crate, `Cargo.lock` or xtask runs the
      whole suite.
- [x] `docs/execution-guide.md` says when the orchestrator uses it and
      when the full suite.

## Execution notes

* **Crates:** xtask.
* **Points:** 3.
* **Model:** sonnet.

## As built

* `cargo xtask ci --affected <range>` (`xtask/src/affected.rs`,
  `ci` and `test` in `xtask/src/main.rs`); it prints the crates that
  run, each with "changed" or "depends on <crate>", or "running
  everything: <why>".
* Tests: unit tests in `affected.rs` (closure, reasons, the more-than-half
  rule at and over the limit, global files, range to diff arguments)
  and in `main.rs` (option parsing, `-p` build and doc commands).
* Measured 2026-12-15 on a warm target directory (clippy already
  built), pinned `nice -n 15 taskset -c 0-7,10-31`: full `cargo xtask
  ci` 4 min 14 s; `cargo xtask ci --affected` on a range changing only
  `pathlamp-rpc` (runs `pathlamp-rpc` and `pathlamp`, 112 test
  executables and doc tests) 51 s.
* The docs step of the story's acceptance criterion 3: the Verify step
  of `docs/execution-guide.md`.
