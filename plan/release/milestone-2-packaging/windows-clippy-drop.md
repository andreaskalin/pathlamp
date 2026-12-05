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

- [x] `cargo clippy --target x86_64-pc-windows-gnu -p codeless-core
      --all-targets -- -D warnings` passes, and the Linux clippy too.
- [x] The interrupts are ignored exactly while the program runs, as
      before (the existing foreground and signal tests pass unchanged).

## Execution notes

* **Crates:** codeless-core (`commands/user.rs`).
* `cargo xtask red --allow-none`.

## As built

* `commands/user.rs`: the ignored interrupts live in a block
  (`let handed = { let _ignored = …; match … };`), so the hold ends at
  the same point as before: after the handover or `held()`, before the
  `Handoff` slot is read. No `drop`, `allow` or `cfg`.
* `tests/sym_providers.rs` (added to the story's scope): the two tests
  that pushed unix-only hints (symlink, escape-byte file names) now
  build them in a `#[cfg(unix)]` block that returns a `Vec` (an empty
  one on other platforms), so `bad` is an array and nothing is `mut`
  without a push. The hints reach the provider in the same order; the
  unix behaviour is unchanged.
* Windows clippy for codeless-core `--all-targets` passes.
* Linux clippy, `cargo fmt --check` and both `user_foreground` test
  files (codeless-core, codeless: 8 passed each) pass unchanged.
