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

* **Settled 2026-12-26.** A step `rust-version` of `cargo xtask ci`, beside `no-c`, also run on its own by
  that name. It reads what a build of the published crates uses: normal and build dependencies on
  every platform, with the default features; not the dependencies of tests, and not xtask. The
  message names the crate, its version, what it needs and what we say. A crate that names no version
  passes: the build in the daily CI sees it. Versions are compared as numbers (`1.9` < `1.92` < `1.92.1`).
* The documents: wherever the READMEs or `docs/` (not `docs/decisions.md` and `docs/research/`, which are records of a date) say `Rust 1.x`,
  it is the number of `Cargo.toml`; and the two READMEs do say it.
* The daily CI: a job of its own, `rust-version`, that builds `pathlamp` with exactly that version, `--locked`,
  release or dev as is cheapest; the number is read from `Cargo.toml`, not written a second time.

* **After the tests were written:** a published crate without a `rust-version` of its own is an error, a
  workspace that publishes nothing passes; `MSRV 1.x` counts as `Rust 1.x`; the job runs in a container, so
  that `ci-container` runs it, and `publish` waits for it. `cargo metadata` joins the features of the whole
  workspace, tests included, so a crate that only a test switches on may be named: strict, and accepted.

## Acceptance criteria

- [x] `cargo xtask ci` fails when a dependency of the build needs a newer Rust than `rust-version`,
      and names it.
- [x] The READMEs, the user guide and `docs/architecture.md` are held to the same number by a test.
- [x] The daily CI builds pathlamp once with that version.

## Execution notes

* **Crates:** xtask, `.github/workflows/ci.yml`. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

**As built:** The step `rust-version` of `ci` (`xtask/src/rust_version.rs`; the walk of the graph is shared with `no-c` in `graph.rs`), a job of that name in the daily CI, and a test over the documents.

**Verified 2026-12-26:** 3 red commits proven. pathlamp was built here once with Rust 1.92.0 itself. The job is first seen in the next run on GitHub. Full `ci` with nine other stories: passed at 5278ce08 at the first try, 461 s.
