# Milestone 0 — Foundation

Goal: a workspace where `cargo xtask ci` passes, licences are
enforced, and test fixtures exist, so that every later story starts
from a working quality gate instead of building one under pressure.
Nothing here is product behaviour; it is the ground every other
milestone in every track stands on.

Phase: 1
Depends on: nothing.

Demo:
```
cargo xtask ci
```
passes on a walking skeleton. Then, as a negative check, adding a
GPL-licensed crate to any `Cargo.toml` in the workspace and re-running
`cargo xtask ci` makes the licence check fail.

The licence is MIT (decision D1 in `docs/decisions.md`, decided
2026-09-27).

The repository is hosted on GitLab and is public from the start
(decision D3, decided 2026-09-27). macOS and Windows jobs are not part
of this milestone; they arrive with term/milestone-5.

⚠️ Andreas creates the GitLab project and gives its address. The
orchestrator does not create projects or push on its own.

## Design notes (apply to all stories)

* Rust edition 2024, on the stable toolchain, pinned in
  `rust-toolchain.toml`. MSRV 1.88 is declared in the workspace
  manifest and checked, not just documented.
* `cargo xtask ci` is the single entry point, both locally and in
  hosted CI: format check, clippy with `-D warnings`, tests,
  `cargo deny check`, and the script tests added in later milestones.
  Each sub-task must also be runnable on its own.
* No C dependencies anywhere in the default build. CI proves this by
  building a static musl target, not by inspecting the dependency
  tree by eye.
* The repository is initialised in this milestone: `git init`, a
  `main` branch, and a first commit containing the existing
  `prompt.md`, `idea-review.md`, `docs/` and `plan/`.

## Stories

* [x] [Workspace scaffold and toolchain](milestone-0-foundation/workspace-scaffold.md) — 3 pts
* [x] [One command for all checks](milestone-0-foundation/xtask-ci.md) — 3 pts
* [ ] [Licence policy enforced](milestone-0-foundation/licence-policy.md) — 3 pts
* [ ] [Fixture corpus](milestone-0-foundation/fixture-corpus.md) — 2 pts

Total: 11 pts
