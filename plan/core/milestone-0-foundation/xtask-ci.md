# One command for all checks

As a maintainer
I want `cargo xtask ci` to run every quality gate, locally and in
hosted CI
so that there is exactly one thing to run before trusting a change,
and hosted CI cannot drift from what a contributor runs by hand.

## Refinement

* `xtask` gains sub-tasks: `fmt` (`cargo fmt --check`), `clippy`
  (`cargo clippy --all-targets -- -D warnings`), `test` (`cargo test
  --workspace`), `deny` (`cargo deny check`, wired up fully once
  `licence-policy` lands), and `scripts` (a no-op until milestone 2
  adds `examples/scripts/`).
* `cargo xtask ci` runs all sub-tasks in sequence and fails on the
  first failure, printing which sub-task failed.
* Each sub-task is also runnable alone: `cargo xtask fmt`, `cargo
  xtask clippy`, and so on, for fast local iteration.
* A hosted CI configuration for GitLab (decision D3),
  `.gitlab-ci.yml`, with two jobs: Linux glibc
  and Linux static musl. Each job's only step of substance is
  `cargo xtask ci` (plus the musl target flag); it must not duplicate
  the checks in YAML.
* macOS and Windows jobs are not part of this story. They are added by
  term/milestone-5, possibly on a second host; because the jobs only
  call `cargo xtask ci`, a second host needs a few lines.
* The musl leg proves the "no C dependencies" hard rule in
  `CLAUDE.md`; it targets `x86_64-unknown-linux-musl`.
* Out of scope: the actual `cargo deny` allow-list content, which is
  `licence-policy`'s job. This story only wires the sub-task to call
  it.

## Acceptance criteria

- [x] `cargo xtask ci` run against a clean workspace exits 0 and
      prints the name of each sub-task it ran.
- [x] `cargo xtask fmt` alone exits nonzero when a file is
      misformatted, without running the other sub-tasks.
- [x] `cargo xtask clippy` alone exits nonzero on a clippy warning
      introduced in a scratch branch used only for this test.
- [x] `cargo xtask ci` exits nonzero and stops at the first failing
      sub-task when `fmt` is deliberately broken, without running
      `test` afterwards.
- [x] A `cargo build --target x86_64-unknown-linux-musl` invocation
      (as run by the musl CI leg) succeeds for the workspace.
- [x] The hosted CI configuration contains no shell steps that
      duplicate a check `cargo xtask ci` already performs (reviewed by
      grep for `cargo fmt`, `cargo clippy`, `cargo test` outside of
      the `xtask` invocation).

## Execution notes

* **Crates:** xtask.
* **Commands:** none.
* **Depends on:** workspace-scaffold.
* **Model:** sonnet.
