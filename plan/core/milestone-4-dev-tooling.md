# Milestone 4 — Development tooling

Goal: two checks the orchestrator can run instead of trusting a
claim. Hosted CI can be reproduced on this machine before a push, and
a story's red step is verified by a command, not by the subagent's
report.

Phase: 3
Depends on: core/milestone-0.

Demo: `cargo xtask ci-container` runs both GitLab jobs locally in the
`rust:1` image and passes; `cargo xtask red main..<branch>` on a story
branch lists each `red:` commit with the tests that failed at it, and
fails on a branch whose red commit already passes.

## Design notes (apply to all stories)

* Development tooling lives in `xtask`; nothing here reaches the
  `codeless` binary or its dependency tree.
* Both commands run external programs (podman, git, cargo) and are
  tested against throwaway workspaces, as `xtask/tests/checks.rs`
  already does. A test that needs podman or network is skipped with a
  message when either is missing, never failed.
* "Nothing is downloaded automatically" is a product rule. Pulling a
  container image when the developer runs `ci-container` is allowed.
* The red-commit rule is in `CLAUDE.md` (Execution) and
  `docs/execution-guide.md`; decision P40.

## Stories

* [x] [Red commits are checked](milestone-4-dev-tooling/xtask-red.md) — 2 pts
* [x] [Hosted CI on this machine](milestone-4-dev-tooling/ci-container.md) — 2 pts
* [ ] [A killed red check does not block the next one](milestone-4-dev-tooling/red-stale-run.md) — 1 pt (2026-10-11)
* [ ] [The licence check reads JSON with a JSON library](milestone-4-dev-tooling/licences-json.md) — 1 pt (2026-10-11)

Total: 6 pts
