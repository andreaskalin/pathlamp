# Release pipeline

As the maintainer
I want a tag pipeline that builds every release artifact, smoke-tests
each one on a runner that exists, and publishes them as a GitHub
release
so that a release is a pushed tag, and a user downloads a checked
file from a stable address.

Split from [Release builds](release-builds.md) on 2026-11-01 (its
"Adjusted" section has the reasons and the open questions; this story
takes the same answers). That story builds the artifacts on one
machine with `cargo xtask release`; this one runs it in CI.

## Adjusted for GitHub (2026-12-13)

The repository and CI moved to GitHub (P93 in `docs/decisions.md`,
[github-move](../milestone-2-packaging/github-move.md)). The refinement below was written on
2026-11-01 for the earlier CI and stays as written; the story is
adjusted against the code again before dispatch, with these GitHub
equivalents as the default:

* The jobs go into `.github/workflows/ci.yml`. The manual button on
  other runs is a `workflow_dispatch` trigger.
* `release-build` runs on `ubuntu-latest` in `container: rust:1`, and
  hands its output to the later jobs with `actions/upload-artifact`
  and `actions/download-artifact`, pinned by commit as every action
  in the workflow is.
* `release-smoke-arm64` runs on `ubuntu-24.04-arm`, GitHub's hosted
  Arm64 runner, free for public repositories.
* `release-publish` creates the GitHub release for the tag with every
  archive and `.sha256` as a release asset, with `permissions:
  contents: write` on that job only and the job's own `GITHUB_TOKEN`:
  no other secret, and no package registry.
* macOS: hosted `macos-latest` runners exist, so a
  `release-smoke-macos` job mirrors the arm64 one from the start.
* `xtask ci-container` already leaves out the jobs without a
  `container:`; it learns only the keys the new container jobs use.

## Refinement

* **Three jobs in `.gitlab-ci.yml`, in the tag pipeline (`v*`) and,
  for the first two, behind a manual button on other pipelines
  (question 7).**
  * `release-build`, on the default x86_64 image: installs zig
    (pinned version, tarball fetched and checked against a sha256
    variable, as `multiplexer-smoke` fetches zellij) and
    `cargo-zigbuild` (`cargo install --locked`), adds the five
    targets, runs `cargo xtask release`, and keeps the output
    directory as job artifacts. The x86_64 smoke runs inside xtask.
    No `allow_failure`: a target that fails fails the job.
  * `release-smoke-arm64`, `tags: [saas-linux-small-arm64]` (GitLab's
    hosted Arm64 runner, not Premium), `needs: [release-build]`:
    unpacks the four aarch64 archives and checks each: `--version`
    prints `<name> <version>`; `run sym.outline path=<a Rust file>`
    answers `tree-sitter` from the default archive and `scopes` from
    the other; `ldd` reports "not a dynamic executable" for the musl
    binaries. One image for the glibc artifacts that is older than
    the build image (for example `debian:11`, glibc 2.31), so the run
    proves the binary does not need the build image's glibc.
  * `release-publish`, `needs` the two above, tag pipelines only, in
    the image `registry.gitlab.com/gitlab-org/cli` (the `release`
    keyword needs `glab`): uploads every archive and `.sha256` to the
    project's generic package registry with `CI_JOB_TOKEN` (package
    named after the binary, version from the tag without the `v`),
    then creates the GitLab release for the tag with `assets:links`
    to each uploaded file. No secret: the job token is enough for
    the project's own registry and release.
* **macOS** is published after `cargo xtask release`'s header check
  only (release-builds, question 10). The `.gitlab-ci.yml` comment
  and `docs/releasing.md` say so and name the condition for the
  missing job: the macOS runner of term 5 (P71). When it exists, a
  `release-smoke-macos` job mirrors the arm64 one.
* **`xtask ci-container`** learns the keys the new jobs use (`tags`,
  `artifacts`, `when`, `release`): tag-only jobs are skipped as
  today; a job whose `tags` name a runner the host is not (any
  `saas-*` tag) is skipped with a line saying why; `when: manual`
  jobs are skipped unless named on the command line. The facts of
  the three jobs join `xtask/tests/release.rs` (rules, `needs`, the
  tag, no `allow_failure`, the pinned zig version with its sha256
  being set).
* **Rehearsal** without a release: a tag such as `v0.1.0-rehearsal`
  runs the whole pipeline; the release it creates is deleted by hand
  afterwards (`docs/releasing.md` says how). The crates `publish` job
  stops at "already exists" as it does today.
* **Not in this story:** the `-bin` package and the Homebrew formula
  that download these files (packages); a Windows build.

## Acceptance criteria

- [ ] `release-build` runs `cargo xtask release` on tags `v*` and
      on a manual run (`workflow_dispatch`), with zig at a pinned
      version checked against a sha256 and `cargo-zigbuild` installed
      `--locked`, keeps the artifacts, and has no `allow_failure`
      (facts in `xtask/tests/release.rs`); a run on a rehearsal tag
      is green.
- [ ] `release-smoke-arm64` runs on `ubuntu-24.04-arm` after
      `release-build`, and for each of the four aarch64 archives
      checks `--version`, the `sym.outline` source (`tree-sitter`
      against `scopes`), and for musl that `ldd` reports no dynamic
      executable; the glibc artifacts run in an image with an older
      glibc than the build image's. The rehearsal run is green.
- [ ] `release-publish` runs on tags after both and creates the
      GitHub release with every archive and checksum file as an asset;
      after the rehearsal, `curl` of each link from a machine not logged in
      downloads the file and `sha256sum --check` passes.
- [ ] `cargo xtask ci-container` runs the Linux check jobs as before,
      leaves out the jobs without a container, skips the tag-only and
      the manual jobs with a line naming each, and fails on a key it
      does not know (tests).
- [ ] `docs/releasing.md` covers the release part of the tag pipeline:
      what each job does, where the files are downloaded from, the
      rehearsal and its clean-up, the hand test on a Mac for the
      first release, and the macOS smoke job.

## Execution notes

* **Crates:** xtask (`container.rs`, `tests/release.rs`); files
  `.github/workflows/ci.yml`, `docs/releasing.md`.
* **Commands:** none.
* **Depends on:** release-builds (the sub-command and its output
  layout). packages depends on this story for its download URLs.
* **Model:** sonnet.
* **Points:** 4.
* **Split roles:** no.
