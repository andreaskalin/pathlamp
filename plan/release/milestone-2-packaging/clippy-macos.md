# clippy passes on macOS

As a maintainer
I want `cargo xtask ci` to pass its clippy step on macOS
so that the macOS job tests the code rather than stopping at a lint.

## Refinement

* **Found 2026-12-13** by github-move's first GitHub run (job `macos`):
  `crates/pathlamp/tests/output_errors.rs:6` imports
  `std::fs::OpenOptions`, used only under `#[cfg(target_os = "linux")]`,
  so clippy fails with `unused import` on macOS (`-D warnings`).
* Move the import under the same `cfg` (or into the function that uses
  it). Then remove `continue-on-error` from the `macos` job in
  `.github/workflows/ci.yml` if the rest of the job passes; a further
  failure there is its own bug story.
* No behaviour: `cargo xtask red --allow-none`.

## Acceptance criteria

- [ ] clippy passes on macOS (the `macos` job's clippy step).
- [ ] The `macos` job passes, or the next failure has its own story and
      the job's `continue-on-error` comment names it.

## Execution notes

* **Crates:** pathlamp (`tests/`), the workflow.
* **Depends on:** none.
* **Points:** 1.
* **Model:** haiku.

## As built

* `crates/pathlamp/tests/output_errors.rs`: the `OpenOptions` import
  moved from the file's top into the `#[cfg(target_os = "linux")]` test
  that uses it. No other file had an import used only on Linux (the other
  gated test files are gated `unix`, which macOS satisfies).
* `.github/workflows/ci.yml` left as it was: the `macos` job keeps
  `continue-on-error: true` and its comment, for the orchestrator to
  remove once the job passes on GitHub.
* No behaviour change, so no red commit (`--allow-none`).
