# The Rust version that pathlamp says it needs is enough

As a reader with an older Rust
I want `cargo install pathlamp` to work with the version that the README names
so that I do not meet an error from a crate I have not heard of.

## Refinement

* **Found 2026-12-26** by comrak-1. The manifests of 0.2.0 say Rust 1.88, and `cargo install` with it
  fails: `tree-sitter` 0.27.1, in the default build, needs 1.90. Nothing checks it. It is 1.92 on
  `main` now, and right.
* A check that costs nothing: `cargo metadata` has the `rust_version` of every crate in the lock
  file; none that a build of pathlamp uses may be above ours. It does not see our own use of a newer
  feature of Rust: clippy's `incompatible_msrv` sees the library's part, a build with 1.92 in the
  daily CI all of it.

## Acceptance criteria

- [ ] `cargo xtask ci` fails when a dependency of the build needs a newer Rust than `rust-version`,
      and names it.
- [ ] The READMEs, the user guide and `docs/architecture.md` are held to the same number by a test.
- [ ] The daily CI builds pathlamp once with that version.

## Execution notes

* **Crates:** xtask, `.github/workflows/ci.yml`. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
