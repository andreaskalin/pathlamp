# The licence check reads JSON with a JSON library

As a maintainer
I want the third-party check to parse `cargo metadata` with
`serde_json`
so that `xtask` does not carry a JSON parser of its own.

## Refinement

* `xtask/src/licences.rs` holds a hand-written JSON parser (about 200
  of its 335 lines) to read `cargo metadata`. It has been a known
  wrinkle since phase 1 (`plan/journal.md`). `serde_json` is in the workspace
  already and in `THIRD-PARTY.md`; `xtask` gains it as a dependency.
* What the check does is unchanged: the same packages are found, the
  same messages are printed for a crate missing from
  `THIRD-PARTY.md` or listed there and not used.
* No behaviour changes, so there is no red step: the existing tests
  of the check stay and pass, the tests of the removed parser go with
  it, and `cargo xtask red` takes `--allow-none` for this branch.

## Acceptance criteria

- [x] `xtask/src/licences.rs` has no JSON parser of its own;
      `cargo metadata`'s output is read with `serde_json`.
- [x] `cargo xtask ci` passes, its third-party step included, and
      still fails for a dependency that is not listed (shown once by
      hand or by an existing test).
- [x] `cargo deny check` passes and `Cargo.lock` gains no package.

## Execution notes

* **Crates:** xtask (`licences.rs`, `Cargo.toml`).
* **Commands:** none.
* **Depends on:** —
* **Model:** haiku.
* **As built (2026-10-11):** `external_packages` reads `cargo metadata`
  with `serde_json::Value`; the hand-written parser and its two tests
  are gone; `external_packages` gained two tests (names, malformed
  input). `Cargo.lock` gains only `serde_json` in xtask's dependencies.
