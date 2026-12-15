# The story check tests what files outside the crates feed

As the orchestrator
I want `cargo xtask ci --affected` to run the tests that read a changed
file outside the crates, and the crate a file was moved out of
so that a story branch cannot pass the check while the full suite would
fail.

## Refinement

* **Found 2026-12-15** by the opus review of the day's merges (rule 7,
  `docs/execution-guide.md`):
  * `is_global` (`xtask/src/affected.rs`) treats only `Cargo.lock`, the
    root `Cargo.toml`, `rust-toolchain*`, `xtask/`, `.cargo/`,
    `fixtures/` and `scripts/` as global; any other file outside
    `crates/` runs no tests. But tests read `docs/scripting-guide.md`,
    `docs/commands.md`, `docs/command-api.md`, `docs/configuration.md`,
    `docs/terminal-setup.md`, `README.md`, `examples/`, `LICENSE` and
    `THIRD-PARTY.md` (`crates/pathlamp/tests/{scripting_guide,user_guide,
    follow_recipe,terminal_setup,mux_smoke,acknowledgements}.rs`,
    `crates/pathlamp-ext/tests/editors.rs`,
    `crates/pathlamp-layout/tests/wrapping.rs` by `include_str!`). A
    story that breaks an example in the scripting guide passes.
  * `diff_args` runs `git diff --name-only`, which reports a rename at
    its new path only; the crate a file moved out of is not tested
    (e.g. a shared test helper included by another crate).
* Simplest sound rule: files outside `crates/` other than `plan/` (and
  the like: `HANDOFF.md`, `untracked/` is not tracked) run everything;
  `--no-renames` so both paths count. Weigh it against mapping each
  file to the crates whose tests read it (fragile: a new test reading a
  new file would be missed).

## Acceptance criteria

- [ ] A range that changes a file under `docs/`, `examples/`, or
      `README.md`, `LICENSE`, `THIRD-PARTY.md` runs the tests that read
      it (or everything), and says why.
- [ ] A file moved between crates marks both crates changed.
- [ ] A range that changes only `plan/` files still runs no tests.

## Execution notes

* **Crates:** xtask.
* **Points:** 2.
* **Model:** sonnet.
