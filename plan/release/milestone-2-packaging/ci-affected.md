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

## Acceptance criteria

- [ ] `cargo xtask ci --affected main..<branch>` runs the test binaries
      of the affected crates only, and says which crates and why.
- [ ] A change to a widely used crate, `Cargo.lock` or xtask runs the
      whole suite.
- [ ] `docs/execution-guide.md` says when the orchestrator uses it and
      when the full suite.

## Execution notes

* **Crates:** xtask.
* **Points:** 3.
* **Model:** sonnet.
