# The user guide's install section

As a reader
I want the user guide to tell me every way to install pathlamp that
really exists, on Ubuntu, Arch and macOS
so that I pick the one for my machine and it works, with no method
described that is not there yet.

## Refinement

Split from [User guide](../milestone-3-documentation/user-guide.md) on 2026-10-31: the guide can
be written now, but its install section may only name install
methods that exist, and those come with release 2 (crate-publish,
release-builds, packages, man-and-completions). This story is the
last of the milestone and starts when those four are merged and
Andreas has published (crate-publish's ⚠️ criteria).

* **Replaces** the guide's "Getting it" section with "Installing":
  `cargo install <name>` from crates.io; the release binaries (one
  per target: Linux x86_64 and aarch64, glibc and static musl, macOS
  aarch64; the build with tree-sitter and the smaller one without;
  how to check the checksum file next to each; copying the static
  binary to a remote host); the packages (AUR `<name>` and
  `<name>-bin`, the `.deb`, the RPM, the Homebrew tap); the manual
  page and the shell completions and where each package puts them.
  Every fact comes from the four release 2 stories' "As built" notes
  and `docs/releasing.md`, not from memory: a package that was
  defined but not published is named as "not yet published" or left
  out, as the story finds it.
* **Order:** the simplest first for each platform: Arch the AUR,
  Ubuntu the `.deb`, macOS the tap, then `cargo install`, then the
  binary.
* **The name** is the renamed one (the rename comes before the
  publish).
* Keeps the user guide's tests green: the test that forbids install
  methods in the section (user-guide criterion 1) is replaced by one
  that asserts each method the section names is one of the list this
  story fixes, so a later edit cannot name a method that does not
  exist without changing the test.
* Out of scope: Windows and the BSDs (best effort, no package), Nix.

## Acceptance criteria

- [ ] The guide's "Installing" section names every install method
      release 2 shipped (`cargo install`, the five release targets
      with their checksums, the published packages, the man page and
      completions), each with the one command to run, and no method
      that does not exist.
- [ ] A test asserts that every install command the section shows is
      in the test's own list of shipped methods, and that each method
      in that list is in the section.
- [ ] `scripts/install-smoke.sh --registry` (or `--container`)
      passes with the command the guide gives for `cargo install`,
      run once by the orchestrator before the story is ticked.
- [ ] The user guide's other tests still pass.

## Execution notes

* **Crates:** pathlamp (tests only). Files: `docs/user-guide.md`,
  `crates/pathlamp/tests/user_guide.rs`.
* **Commands:** none.
* **Depends on:** user-guide; release 2's crate-publish (published),
  release-builds, packages, man-and-completions.
* **Model:** haiku.
* **Points:** 2.
* **Split roles:** no.
