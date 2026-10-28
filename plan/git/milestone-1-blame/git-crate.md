# The git crate

As an implementer of the next two stories
I want the `codeless-git` crate and the `git` command module to exist
so that the blame parser and the commit command can be built in
parallel worktrees without both creating the same files.

## Refinement

* Added on 2026-10-28, when the milestone was adjusted against the
  code: wave 2 has two stories that would otherwise both create
  `crates/codeless-git` and `crates/codeless-core/src/commands/git.rs`
  and conflict on merge.
* `crates/codeless-git`: `Cargo.toml` and an empty `src/lib.rs` with
  the crate's doc comment (what it is: parsers and document builders
  for git's output, pure, no I/O; what it is not: it never starts a
  program). In the workspace `members` and `[workspace.dependencies]`
  of the root `Cargo.toml`, as `codeless-index` is. Depends on
  `codeless-model` and `codeless-text` only, per the crate table.
* `codeless-core` depends on it (`crates/codeless-core/Cargo.toml`),
  and `commands/git.rs` exists with a `register` that registers
  nothing yet, listed in `commands/mod.rs` between `fs` and `help` as
  the modules are ordered there.
* No new third-party dependency: nothing to add to `THIRD-PARTY.md`.
* No behaviour: `cargo xtask red --allow-none`.

## Adjusted (2026-10-28, against the code)

* Written as part of the adjustment; see the milestone's section.
* **Files touched:** `Cargo.toml`, `crates/codeless-git/Cargo.toml`,
  `crates/codeless-git/src/lib.rs` (new),
  `crates/codeless-core/Cargo.toml`,
  `crates/codeless-core/src/commands/mod.rs`,
  `crates/codeless-core/src/commands/git.rs` (new).
* **Split roles:** none.
* **Points:** 1. **Model:** haiku.

## Acceptance criteria

- [ ] `cargo xtask ci` passes with the crate in the workspace,
      `cargo deny check` included.
- [ ] `rpc.discover` lists no `git.*` command yet, and the `git`
      module is registered (a test that `register_all` succeeds with
      it covers that).

## Execution notes

* **Crates:** codeless-git (new), codeless-core.
* **Commands:** none.
* **Depends on:** ext 1's user-commands merged (for `spawn::run`,
  which wave 2 needs; this story itself needs nothing).
* **Model:** haiku.
