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

## Adjusted (2026-11-01, against the code)

The story was written on 2026-10-13, before tree-sitter (code 5) and
before P81. Read beside the code it is stale in most points. It is
split: this story builds the artifacts on one machine (`cargo xtask
release`); the new story [Release pipeline](release-pipeline.md) runs
that in GitLab CI, smoke-tests on the runners that exist, and
publishes a GitLab release. Together 9 points (5 + 4) instead of 5.

* **What exists and is reused.**
  * `xtask/src/main.rs`: `Options` (`target`, `features`,
    `no_default_features`, `root`), `feature_args_for`,
    `cargo_command`, and `size` with `size_command` and
    `release_binary`. `size` already builds the binary twice, with
    the default features and with `--no-default-features`, `--release
    --locked -p pathlamp --bin pathlamp` (P79). That pair of builds is
    this story's pair, per target. `release_binary` writes the name
    `pathlamp` into the path by hand.
  * `rust-toolchain.toml` pins 1.98.1 with one extra target,
    `x86_64-unknown-linux-musl`.
  * `.gitlab-ci.yml`: the `linux-musl` job builds the grammars on
    x86_64 musl with `musl-tools`; `multiplexer-smoke` downloads a
    pinned zellij release and checks its sha256 before unpacking it,
    the pattern for any tool a job needs that no Debian package gives.
    The tag pipeline (`publish`, `install-smoke`) and its facts in
    `xtask/tests/release.rs` are where release jobs go.
  * `xtask/src/container.rs` accepts a fixed key set per job (`stage`,
    `image`, `variables`, `script`, `rules`, `needs`, `environment`,
    `id_tokens`) and fails on any other; it skips tag-only jobs.
  * `pathlamp run sym.outline path=<file>` answers `"source":
    "tree-sitter"` from the default build and `"scopes"` without it
    (`crates/pathlamp/tests/run_outline.rs`), with no terminal. That
    is the smoke test that proves grammars compiled by a cross
    compiler work on the target: `--version` alone proves only that
    the binary starts.
  * `scripts/install-smoke.sh` checks `--version` prints
    `pathlamp <workspace version>`.
  * There is no `[profile.release]` anywhere: `cargo build --release`
    and `cargo install` give unstripped binaries. The 24.6 MB and
    13.3 MB above were stripped by hand. A musl tarball was also made
    by hand on 2026-10-18 (binary and a checksum file inside the
    archive, which is the wrong place: a checksum must sit beside
    what it checks).
* **What the story got wrong or left open.**
  * **`cargo-dist` does not fit GitLab.** Checked on 2026-11-01 from
    its own docs and repository: dist is maintained (0.33.1 on
    2026-10-21, commits on 2026-10-30), but its "Supported CI
    providers" page lists one provider, GitHub Actions, and puts
    GitLab under "future CI providers", "no specific timeline". Its
    hosting is GitHub Releases or a plain static file server. Using
    it here would mean a GitHub mirror and a workflow under the
    private account, which is the term 5 question Andreas has not
    taken (P71: GitLab's open-source programme, later). So: no dist.
    An `xtask release` sub-command drives `cargo zigbuild`, and a
    GitLab job calls it, as every other check is `cargo xtask ...`
    called from a job of a few lines. Question 1.
  * **Five artifacts are ten** (P81, the last refinement bullet):
    five targets, each with the default features (tree-sitter) and
    without (`--no-default-features`, no C, smaller). The second
    build has a suffix in its file name; question 2.
  * **"No C library to link" is false now.** The default build
    compiles ten grammars, generated C, through the `cc` crate.
    `musl-tools` gives `x86_64-linux-musl-gcc` only. For aarch64 Linux
    (glibc and musl) and macOS the C must be cross-compiled.
    `cargo-zigbuild` 0.24.0 (2026-10-21) does that: it sets
    `CC_<target>`, `CXX_<target>`, `AR_<target>` and
    `RANLIB_<target>` to `zig cc` wrappers (its `src/zig/cargo_env.rs`),
    so `cc` compiles the grammars with zig for the target. Zig bundles
    glibc, musl and the macOS libc headers; zigbuild's own CI builds
    `aarch64-apple-darwin` on Ubuntu with no Apple SDK, and needs
    `SDKROOT` only for C that uses more than libc (its aws-lc test).
    The grammars use libc only (`stdio`, `stdlib`, `string`,
    `wctype`, `stdbool`, `stdint`), so no SDK is expected, but this is
    the story's first thing to verify. Question 11 says what to do
    if an SDK proves necessary. `-C target-feature=+crt-static` is
    not supported through zig for glibc, so static means musl, as
    planned.
  * **Zig comes from a download.** Zig is in no Debian suite
    (checked 2026-11-01). Pin 0.17.0 (2026-10-01, a version
    zigbuild 0.24.0's own CI tests) and fetch its Linux x86_64
    tarball with a sha256 check, as `multiplexer-smoke` fetches
    zellij. `pip install ziglang` (0.17.0) is the same download by
    another road. The hard rule "nothing is downloaded automatically"
    is about the program, not about CI installing its tools.
    `cargo-zigbuild` is a build tool installed as `cargo-deny` is, not
    a dependency: no `THIRD-PARTY.md` line, `cargo deny` unaffected.
  * **The glibc builds pick their floor.** A plain `cargo build` on
    `rust:1` links the image's glibc (2.36 or newer) and the binary
    refuses to start on an older host. Through zig the target
    carries the floor (`aarch64-unknown-linux-gnu.2.17`), so both
    glibc builds go through zigbuild too, not only the non-native
    ones. Question 5. The same for macOS: zig's default minimum
    version (13.0 for current zig) differs from rustc's (11.0);
    `MACOSX_DEPLOYMENT_TARGET` sets it. Question 6.
  * **The first macOS compile.** Term 5's cross-check (`cargo check
    --target aarch64-apple-darwin` in the Linux job, P71 (2), decided)
    is not in `.gitlab-ci.yml` yet, and `rust-toolchain.toml` lists
    only the musl target. This story is the first time the workspace
    compiles for macOS. A small compile error in `pathlamp-platform`
    is fixed here if it is a line or two; anything larger stops the
    story and is reported (it belongs to term 5's macos story).
  * **The name is not final** ([The project's new name](../milestone-2-packaging/rename.md) is
    open). The artifact name and the binary's path come from `cargo
    metadata` (the binary crate's bin target name and the workspace
    version), never from a string in xtask. `release_binary` and
    `size` take the name from the same place. Then the rename
    changes nothing in this story's code.
  * **The checksum format** was open ("e.g. `sha256sum` output"). One
    `<archive>.sha256` beside each archive, in `sha256sum`'s format
    (`<hex>  <file name>`), so `sha256sum --check <archive>.sha256`
    works in the download directory, and a `PKGBUILD` can read the
    hex from it. Question 9.
  * **"Building for a target outside the list is not part of the
    output"** cannot be tested as written. Replaced: the target list
    is a constant in xtask; `--target` with a triple outside it is
    refused with a message that names the list; the artifact set is
    exactly what the constant says. Both are unit tests.
  * **Where the smoke tests can run.** x86_64 glibc and musl: on the
    build host, inside `cargo xtask release`. aarch64 glibc and musl:
    GitLab's hosted `saas-linux-small-arm64` runner (2 vCPU, 8 GB,
    not marked Premium, checked 2026-11-01), a job of the pipeline
    story. macOS: no runner (P71 open; hosted macOS runners are for
    "open source programs and customers in Premium and Ultimate").
    What can be done now: xtask reads the artifact's header and fails
    unless it is a 64-bit Mach-O for arm64. The binary is run by hand
    on a Mac at the first release and in CI when term 5's macos job
    exists. Question 10.
  * **Points.** Cross-compiling C through zig to three foreign
    targets with proof of static linking, archives, checksums and a
    smoke run is a story; the GitLab jobs on two runner kinds, the
    package registry upload and the release are another. 5 + 4.
  * **Stripping** is nowhere decided. Question 4.
* **Files touched:** `xtask/src/main.rs` (usage, dispatch,
  `release_binary` and `size` through the metadata name), new
  `xtask/src/release.rs`, `xtask/tests/release.rs` (or a new test
  file beside it), `rust-toolchain.toml` (the five targets),
  `Cargo.toml` (`[profile.release]`, question 4), `docs/releasing.md`
  (a "Release builds" section: tools, pinned versions, how to run it
  by hand, what it produces), `.gitignore` if the output directory
  is not under `target/`. Not `.gitlab-ci.yml` and not
  `container.rs`: those are the pipeline story's.
* **Contracts:** none change. No command, no crate dependency.
* **Split roles:** none (no sanitising, no source mapping, no main
  loop).
* **Order:** before release-pipeline, which calls what this builds;
  after rename if the name arrives first, else independent of it
  (the name is read, not written). packages depends on both.
* **Points 5 → 5 here + 4 in release-pipeline.**
* **Model:** opus. The first cross build of C through zig to macOS
  and musl aarch64 is where the surprises are; a weaker model
  loosens the criteria instead of reporting.
* **Open questions for Andreas** (recommended defaults in brackets).
  Background: nothing is built for other machines yet; the first
  release is the first time these choices show.
  1. **Tooling.** `cargo-dist` runs only on GitHub Actions (its docs:
     GitLab is "requested", no timeline). Options: (A) a `cargo xtask
     release` sub-command driving `cargo zigbuild` with a pinned
     zig, called by a GitLab job; (B) dist on a public GitHub mirror
     under the private account, pushed from GitLab, releases on
     GitHub. [A: everything stays on GitLab, one tool chain for every
     target, and no second host for the one release job.]
  2. **The smaller build's suffix.** Each target gets two archives;
     the one without tree-sitter needs a name part. Options:
     `-no-tree-sitter`, `-small`, `-lite`. [`-no-tree-sitter`: it says
     what is missing, which is what the user chooses by.]
  3. **What an archive holds.** Options: the binary alone; the binary
     with `LICENSE`; also the manual page and the three completion
     files (generated, committed, `docs/releasing.md` says where each
     installs). [Binary, `LICENSE`, manual page, completions, all at
     the archive's top level: the packages story and anyone copying
     by hand get the whole set from one download, and the files
     already exist.]
  4. **Stripping.** Today nothing is stripped. Options: `strip =
     true` in `[profile.release]` for the whole workspace (every
     release build, `cargo install` included, is the small one;
     panic backtraces lose function names); strip only the archives
     in xtask (`cargo install` stays big); no stripping. [`strip =
     true` in the profile: `cargo install` users get the 13 MB
     binary too, and a read-only viewer's backtraces are worth less
     than 11 MB on every install.]
  5. **The oldest glibc the glibc builds run on.** Zig can pin it
     (`.2.17`, CentOS 7 era, rustc's own floor; `.2.28`, Debian 10
     era, zig's default; or the build image's, 2.36 or newer, which
     excludes Ubuntu 22.04). [2.17, written on the target: the
     widest floor costs nothing, and a user who needs no glibc at all
     takes the musl build.]
  6. **The oldest macOS.** `MACOSX_DEPLOYMENT_TARGET`: 11.0 (rustc's
     floor for Apple silicon; every Apple-silicon Mac can run 11) or
     13.0 (zig's default). [11.0, set explicitly, so zig's default
     cannot move it.]
  7. **When the cross builds run.** Ten release builds with grammars
     take long on the shared runners, which already ran out of disk
     once. Options: every push; tag pipelines only; tag pipelines
     plus a manual button on other pipelines. [Tags plus manual: a
     tag must never be the first time the matrix runs, and the
     button gives that without paying on every push.]
  8. **Where the artifacts live.** Options: a GitLab release on the
     tag whose asset links point at files in the project's generic
     package registry (stable URLs, no login on a public project,
     the `release` keyword with `assets:links`); job artifacts only
     (expire, URLs change per pipeline). [The release with the
     package registry: that is what the `-bin` package, a Homebrew
     formula and a user's `curl` need.]
  9. **Checksums.** One `.sha256` beside each archive in `sha256sum`
     format; or one `SHA256SUMS` for the whole release; or both.
     [One per archive: `sha256sum --check` works on a single
     download, which is how the file is used.]
  10. **macOS without a runner.** Options: publish the macOS archives
      after the header check only, with a hand test on a Mac at the
      first release, and a CI smoke when term 5's job exists; or hold
      macOS back from the release until a runner exists. [Publish
      after the header check and the hand test: the platform is
      first-class, and the hand test is cheap for one release.]
  11. **If the grammars need an Apple SDK on macOS.** Not expected
      (libc headers only), but if `zig cc` fails without `SDKROOT`:
      stop and report, or fetch a third-party copy of the SDK in CI
      as zigbuild's own tests do? [Stop and report: the SDK is
      Apple's, under Apple's licence; what to do with it is not an
      implementer's call.]

## Adjusted for GitHub (2026-12-13)

The repository and CI moved to GitHub (P93 in `docs/decisions.md`,
[github-move](../milestone-2-packaging/github-move.md)). The section of 2026-11-01 above stays
as written; what the move changes, for the adjustment before dispatch:

* Where it names the earlier CI file, read `.github/workflows/ci.yml`.
* Question 1 opens again: `cargo-dist`'s one CI provider is GitHub
  Actions and its hosting GitHub Releases, which is now where the
  project is. Options: (A) `cargo xtask release` driving
  `cargo zigbuild`, called by a workflow job, as planned; (B)
  `cargo-dist`.
* Question 8: the default becomes a GitHub release with the archives
  as assets (release-pipeline).
* Question 10: hosted macOS runners (`macos-latest`, Apple silicon)
  exist, so the macOS archives can be smoke-tested in CI, not only by
  their header and a hand test.
* The aarch64 smoke runs on GitHub's `ubuntu-24.04-arm` runner.

## Acceptance criteria

- [ ] `cargo xtask release` builds the binary for the five targets
      (Linux x86_64 glibc and musl, Linux aarch64 glibc and musl,
      macOS aarch64), each with the default features and with
      `--no-default-features`, through `cargo zigbuild`, `--release
      --locked`, with the glibc floor and the macOS minimum version
      from questions 5 and 6 on the command line; the target list is
      a constant, `--target <triple>` restricts a run to listed
      targets, and a triple outside the list is refused with a
      message naming the list. Unit tests cover the command lines and
      the refusal.
- [ ] The run leaves ten archives in its output directory,
      `<name>-<version>-<target>.tar.gz` and
      `<name>-<version>-<target><suffix>.tar.gz` (question 2), where
      `<name>` and `<version>` come from `cargo metadata`, not from a
      string in xtask (a unit test over a metadata fixture with
      another package name); each holds what question 3 says, at its
      top level, the binary executable. `release_binary` and `size`
      take the name from the same place.
- [ ] Beside each archive is `<archive>.sha256` in `sha256sum`'s
      format, and `sha256sum --check` of each passes in the output
      directory (a test over a written archive).
- [ ] Before archiving, xtask inspects each binary's header and fails
      the run naming the artifact when: a musl binary has an ELF
      `PT_INTERP` segment (it is not static); a Linux binary is not
      an ELF for its target's machine; the macOS binary is not a
      64-bit Mach-O for arm64. Unit tests on synthetic headers, one
      per failure.
- [ ] For the host's target (x86_64 Linux, both archives) the run
      executes the built binary: `--version` prints `<name>
      <version>`, and `run sym.outline path=<a Rust file>` answers
      `"source": "tree-sitter"` from the default archive and
      `"scopes"` from the other; a wrong answer fails the run. The
      check is a function tested with a stand-in script.
- [ ] `docs/releasing.md` has a "Release builds" section: the tools
      and their pinned versions (zig, cargo-zigbuild), how to install
      them, how to run `cargo xtask release` by hand, what it
      produces and where; it refers to nothing under `plan/`.
- [ ] `cargo xtask ci` and `cargo xtask ci --no-default-features`
      pass; the no-C check is unchanged.

## Execution notes

* **Crates:** pathlamp (`Cargo.toml` profile only), xtask.
* **Commands:** none.
* **Depends on:** none in code; rename, if the name arrives first.
* **Model:** opus (see "Adjusted").
