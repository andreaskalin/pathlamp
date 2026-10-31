# Release builds

As a user on a remote machine
I want a static binary built for my exact platform
so that I can copy one file to a fresh host and run it, with nothing
else to install.

## Refinement

* Uses `cargo-dist` to define and drive the release build matrix, and
  `cargo-zigbuild` for cross compilation to the non-native targets —
  the research's explicit recommendation, since `cross` has had no
  release since 2023-02 and is treated as stale.
* Target list, exactly: Linux x86_64 glibc, Linux x86_64 musl, Linux
  aarch64 glibc, Linux aarch64 musl, macOS aarch64. This matches
  `docs/architecture.md`'s platform table ("First-class, tested in
  CI") and adds no targets beyond it.
* The musl builds are what make the "static binary copied to a fresh
  remote host runs" demo possible: no dependency on the host's glibc
  version, and — because the workspace has no C dependencies in the
  default build (a hard rule) — no C library to statically link
  against in the first place.
* Every artifact is published with a checksum file alongside it
  (e.g. `sha256sum` output), so a script or a package manager can
  verify what it downloaded before running it.
* CI builds and smoke-tests every target on every release; a target
  that fails to build fails the release, it does not get silently
  skipped.
* Windows and BSD targets are explicitly out of scope for this story:
  `docs/architecture.md` marks them best-effort, and this story's
  target list is the first-class set only.

* **Two builds per target** (Andreas, 2026-10-31, code 5's demo): the
  release binaries are built with `--features tree-sitter` (D7), and
  each target also gets a smaller build without it (stripped, 24.6 MB
  against 13.3 MB on Linux x86_64, 2026-10-31), as a second download.
  Whether `cargo install` gets the feature by default is a separate
  question (D7 and `CLAUDE.md`'s "no C dependencies in the default
  build").

## Acceptance criteria

- [ ] A release build produces exactly the five artifacts named above,
      each for the correct target triple.
- [ ] The musl Linux artifacts are statically linked, verified by
      inspecting the binary for dynamic dependencies (e.g. via `ldd`
      reporting "not a dynamic executable" or equivalent).
- [ ] Each artifact is accompanied by a checksum file, and verifying
      the checksum against the artifact succeeds.
- [ ] A smoke test runs each built binary with `--version` (or
      equivalent) in CI and checks it exits 0.
- [ ] Building for a target outside the defined list (attempted
      deliberately in a test) is not part of the release job's output.

## Execution notes

* **Crates:** codeless, xtask.
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet.
