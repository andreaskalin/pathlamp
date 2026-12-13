# Packages

As a reader
I want to install pathlamp with my distribution's normal package
manager
so that I do not have to build from source or manage a binary by hand
on Ubuntu, Arch or macOS.

## Refinement

* Packages built: an AUR package `pathlamp` (builds from source) and
  `pathlamp-bin` (installs the prebuilt binary), a Debian package
  (`.deb`), an RPM package, and a Homebrew tap formula. No others.
* Every package installs the single static binary from the
  `release-builds` story; none of them compile anything the release
  build did not already produce, except the source-based AUR
  `pathlamp` package, which is expected to build from the published
  crate.
* Packaging metadata (description, licence field, dependencies)
  states pathlamp's licence as MIT and lists no runtime
  dependencies beyond what each packaging format requires as
  boilerplate — consistent with the no-C-dependency, single-binary
  design.
* Publishing the AUR package and the Homebrew tap needs Andreas's own
  accounts (this milestone's ⚠️ markers); this story produces the
  package definitions and build/test steps that are ready to publish
  the moment those accounts are available — it does not block on
  having them to make progress.
* The Debian and RPM packages are built and tested for installability
  in CI (install into a fresh container image, run `pathlamp
  --version`) even before any is uploaded to a public repository,
  since installability does not depend on the account gates.
* Out of scope: a Nix flake or any packaging format not named above.

## Acceptance criteria

- [ ] The `.deb` package installs cleanly in a fresh container image
      and `pathlamp --version` runs afterwards.
- [ ] The RPM package installs cleanly in a fresh container image and
      `pathlamp --version` runs afterwards.
- [ ] The `pathlamp-bin` AUR `PKGBUILD` installs the correct prebuilt
      binary for the build machine's architecture, verified in a
      containerised Arch build.
- [ ] The `pathlamp` AUR `PKGBUILD` builds from source successfully in
      a containerised Arch build.
- [ ] The Homebrew tap formula installs on a macOS CI runner and
      `pathlamp --version` runs afterwards.
- [ ] Every package's licence metadata field reads "MIT OR
      Apache-2.0".

## Execution notes

* **Crates:** pathlamp.
* **Commands:** none.
* **Depends on:** release-builds.
* **Model:** sonnet.
