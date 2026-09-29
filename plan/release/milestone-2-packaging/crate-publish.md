# Publishing the crate

As a maintainer
I want the codeless crate reserved and publishable on crates.io
so that `cargo install codeless` works, and the name cannot be taken
by someone else while the project is still being built.

## Refinement

* ⚠️ As of 2026-09-27, `codeless` is unregistered on crates.io.
  Reserving it requires Andreas's own crates.io account — this story
  produces everything needed to publish (correct `Cargo.toml`
  metadata, a `cargo publish` dry run that succeeds) but the actual
  reservation and first publish is Andreas's action, not something a
  subagent can complete unattended.
* `Cargo.toml` for the `codeless` binary crate carries accurate
  metadata for crates.io: licence "MIT", description,
  repository link, and the keyword/category fields crates.io expects
  — checked with `cargo publish --dry-run`, which validates the
  package without uploading it.
* Workspace crates that are implementation detail (the internal
  `codeless-*` library crates) are not published separately unless a
  later track's plan calls for it; this story only prepares the
  `codeless` binary crate for publication, matching the demo
  (`cargo install codeless`).
* Versioning follows semantic versioning from 1.0, as
  `docs/command-api.md` already states for `api_version`; before 1.0,
  this story documents that any release may break compatibility, so a
  0.x publish does not imply a stability promise it cannot keep.
* Out of scope: actually running `cargo publish` against the real
  crates.io registry — that step needs the account from the ⚠️ above
  and is Andreas's to run once this story's preparation is done.

## Acceptance criteria

- [ ] `cargo publish --dry-run` for the `codeless` binary crate
      succeeds with no warnings about missing required metadata.
- [ ] `Cargo.toml`'s `license` field reads exactly "MIT OR
      Apache-2.0".
- [ ] `cargo package --list` for the `codeless` crate includes the
      `LICENSE` and `THIRD-PARTY.md` files.
- [ ] A CI check fails the build if the crate's version in
      `Cargo.toml` does not match the version referenced in the
      latest changelog entry (or equivalent release-tracking file).
- [ ] The publishing steps are documented as a runbook naming exactly
      which action is Andreas's manual step (creating/using the
      crates.io account) versus which is automated.

## Execution notes

* **Crates:** codeless.
* **Commands:** none.
* **Depends on:** release-builds.
* **Model:** sonnet.
