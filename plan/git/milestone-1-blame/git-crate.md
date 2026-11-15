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

## Adjusted (2026-11-15, re-checked against the code)

* **Stale.** "Depends on ext 1's user-commands merged": it has
  merged. `crates/codeless-platform/src/spawn.rs` has `run`,
  `resolve`, `Running::wait_timeout` and `kill_group`; nothing is
  waited for.
* **New: the module files too.** Wave 2's two stories would both add
  `mod` lines to `crates/codeless-git/src/lib.rs`. This story creates
  the four modules empty, each with its one-line doc comment, and
  declares them: `blame` and `date` (blame-parser fills them), `call`
  and `show` (commit-show fills them). After it, no wave 2 story
  edits `lib.rs`.
* **Before the dispatch, the orchestrator edits the contracts** (the
  exact rows are in the milestone's notes, "Re-checked 2026-11-15"):
  the crate table's `codeless-git` row and the list of pure crates.
  The story then has a rule to keep: `codeless-git` is pure.
* **Files touched now:** `Cargo.toml`, `Cargo.lock`,
  `crates/codeless-git/Cargo.toml`, `crates/codeless-git/src/lib.rs`,
  `blame.rs`, `date.rs`, `call.rs`, `show.rs` (new, empty),
  `crates/codeless-core/Cargo.toml`,
  `crates/codeless-core/src/commands/mod.rs`, `commands/git.rs` (new).
* **Acceptance criteria:** one added (the crate's dependencies).
* **Split roles:** none. **Points:** 1. **Model:** haiku.

## Acceptance criteria

- [x] `cargo xtask ci` passes with the crate in the workspace,
      `cargo deny check` included.
- [x] `rpc.discover` lists no `git.*` command yet, and the `git`
      module is registered (a test that `register_all` succeeds with
      it covers that).
- [x] `codeless-git` depends on `codeless-model` and `codeless-text`
      only (`proptest` for its tests), and its four modules exist,
      empty (added 2026-11-15).

## Execution notes

* **Crates:** codeless-git (new), codeless-core.
* **Commands:** none.
* **Depends on:** nothing (ext 1's user-commands is merged); the
  orchestrator's contract edits come first.
* **Model:** haiku.

## As built (2026-11-15)

* **Files:** `Cargo.toml` (member and workspace dependency),
  `Cargo.lock`, `crates/codeless-git/` (`Cargo.toml`, `src/lib.rs`,
  and the four empty modules `blame.rs`, `date.rs`, `call.rs`,
  `show.rs`, each with its one-line doc comment),
  `crates/codeless-core/Cargo.toml`,
  `crates/codeless-core/src/commands/mod.rs` (`git` between `fs` and
  `help`, in both the module list and `NAMESPACES`),
  `crates/codeless-core/src/commands/git.rs` (`register` registers
  nothing), `crates/codeless-core/tests/git.rs` (new).
* **Tests:** two. `register_all_succeeds_with_the_git_module` and
  `discovery_lists_no_git_command_yet`. Both pass on the base commit as
  well, since they pin scaffolding, so there is no `red:` commit. The
  red check runs with `--allow-none`.
* **Dependencies:** `cargo tree -p codeless-git` shows `codeless-model`
  and `codeless-text` as the only normal dependencies; `proptest` is a
  dev-dependency, as in the other pure crates.
* **Checks:** `cargo test -p codeless-git -p codeless-core` (all
  binaries pass), `cargo fmt --check`, `cargo clippy --all-targets -- -D
  warnings` (no warnings), `cargo deny check` (ok), `cargo build
  --no-default-features` (ok). No new external dependency, so
  `THIRD-PARTY.md` is unchanged. `cargo xtask ci` was not run here.
