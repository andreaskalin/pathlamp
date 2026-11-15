# clippy for Windows passes

As a maintainer
I want `cargo clippy --target x86_64-pc-windows-gnu` to pass
so that the Windows stories start from a clean lint.

## Refinement

* **Known since 2026-11-14** (`HANDOFF.md`, "Known, not yet a story");
  a cleanup, no behaviour change. `crates/codeless-core/src/commands/user.rs`
  holds the ignored interrupts as `let ignored =
  signals::ignore_interrupts().ok();` and ends the hold with
  `drop(ignored);`. On Windows `codeless_platform::signals::Interrupts`
  has no `Drop`, so clippy's `drop_non_drop` fails there.
* Fix: hold it in a block whose end ends the hold (`let handed = { let
  _ignored = …; match … };`), the same order of events on every
  platform; no `cfg` outside codeless-platform; no `allow`.
* **Split roles:** none (no change in when the hold ends; the
  foreground tests guard it). **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] `cargo clippy --target x86_64-pc-windows-gnu -p codeless-core
      --all-targets -- -D warnings` passes, and the Linux clippy too.
- [ ] The interrupts are ignored exactly while the program runs, as
      before (the existing foreground and signal tests pass unchanged).

## Execution notes

* **Crates:** codeless-core (`commands/user.rs`).
* `cargo xtask red --allow-none`.

## As built

* `commands/user.rs`: the ignored interrupts live in a block
  (`let handed = { let _ignored = …; match … };`), so the hold ends at
  the same point as before: after the handover or `held()`, before the
  `Handoff` slot is read. No `drop`, `allow` or `cfg`.
* Windows clippy for codeless-core's lib no longer reports `user.rs`.
  The criterion is **not fully met**: `--all-targets` still fails on
  four errors in `crates/codeless-core/tests/sym_providers.rs` (lines
  260 and 336: `unused_mut` and `useless_vec`, Windows-only because the
  code that pushes to the vecs is `cfg(unix)`). Left for a separate
  story; this one touched `user.rs` only.
* Linux clippy, `cargo fmt --check` and both `user_foreground` test
  files (codeless-core, codeless: 8 passed each) pass unchanged.
