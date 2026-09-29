# Workspace scaffold and toolchain

As a maintainer
I want a Cargo workspace with the toolchain pinned and the crates
stubbed out
so that every later story has a place to put code and a reproducible
build from the first commit.

## Refinement

* A Cargo workspace at the repository root with a `crates/` directory
  and an `xtask/` directory, per `docs/architecture.md`'s crate table.
* Skeleton crates created with empty but compiling code:
  `codeless-platform`, `codeless-text`, `codeless-model`,
  `codeless-command`, and the `codeless` binary crate.
  `codeless-platform` is created here, empty, because two tracks add
  modules to it (core: `ipc`, `dirs`; terminal: `signals`, `tty`,
  `clipboard`). Other crates in the table are added by the tracks that
  own them; this story does not pre-create them.
* `rust-toolchain.toml` pins a specific stable release; the workspace
  `Cargo.toml` declares `edition = "2024"` and `rust-version = "1.88"`
  so a too-old toolchain fails to build with a clear message.
* A `LICENSE` file at the root with the MIT licence, and
  `license = "MIT"` in the workspace manifest (decision D1).
* Top-level `README.md` (project-facing, distinct from the plan
  tracks) and a `.gitignore` covering `target/` and editor files.
* `git init`, default branch `main`, first commit containing the
  scaffold plus the pre-existing `prompt.md`, `idea-review.md`,
  `docs/` and `plan/` trees, per the milestone's design notes.
* Out of scope: `cargo xtask ci` doing real work (next story), and any
  crate other than the four listed above.

## Acceptance criteria

- [ ] `cargo build --workspace` succeeds from a clean checkout.
- [ ] `cargo metadata` lists exactly `xtask`, `codeless-platform`,
      `codeless-text`, `codeless-model`, `codeless-command` and
      `codeless` as workspace members.
- [ ] `rustc --version` inside the checkout matches the pin in
      `rust-toolchain.toml`.
- [ ] `git log` shows one commit on `main` containing `prompt.md`,
      `idea-review.md`, `docs/` and `plan/`.
- [ ] `cargo build` fails with a readable error when
      `rust-version` in the workspace manifest is temporarily raised
      above the pinned toolchain (verifies the MSRV declaration is
      live, not decorative).

## Execution notes

* **Crates:** xtask, codeless-platform, codeless-text, codeless-model,
  codeless-command, codeless.
* **Commands:** none.
* **Depends on:** none.
* **Model:** haiku.
