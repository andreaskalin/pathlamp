# Hosted CI on this machine

As a maintainer
I want to run the GitLab CI jobs locally, in the same image, with one
command
so that a push does not discover what my machine's toolchain hid.

## Refinement

* `.gitlab-ci.yml` has two jobs, `linux-glibc` and `linux-musl`, in
  the `rust:1` image. Each installs the toolchain from
  `rust-toolchain.toml`, installs `cargo-deny`, and runs `cargo xtask
  ci`.
* **`cargo xtask ci-container [JOB…]`** runs the named jobs, or all,
  each in a fresh container of the job's image, with podman (docker
  when podman is missing; `--engine` overrides). The repository is
  mounted read-only at a path inside the container and copied to a
  writable work directory there, so the job sees the committed and
  uncommitted files of the working tree, and cannot change them.
* **The jobs are read from `.gitlab-ci.yml`**, not repeated in xtask:
  the image (`default.image` or the job's own), the `variables`, and
  each job's `script` lines, run in order with `set -e` semantics. Only
  what our file uses is supported; any other key in a job (`rules`,
  `services`, `artifacts`, `before_script`, …) is an error naming the
  key, so the file cannot drift into something the local run silently
  ignores. A YAML parser dependency is allowed (record it in
  `THIRD-PARTY.md`, `cargo deny check`).
* Caches: the job's `CARGO_HOME` and `target` live in named volumes
  per job (`codeless-ci-<job>-cargo`, `-target`), so a second run does
  not download crates or rebuild everything. `--fresh` drops them
  first.
* Output streams through; the command prints a summary per job (passed
  or failed, duration) and exits nonzero when any job failed.
* Pulling the image happens only because the developer ran the
  command (product rule "nothing is downloaded automatically" does not
  apply to xtask; see the milestone's notes).
* Not part of `cargo xtask ci`: it needs a container engine and the
  network on first run.
* Out of scope: macOS and Windows jobs (term 5); GitLab features our
  file does not use.

## Acceptance criteria

- [x] Parsing: a unit test reads the real `.gitlab-ci.yml` and yields
      two jobs with image `rust:1`, the `CARGO_HOME` variable, and
      their script lines in order.
- [x] A job with an unsupported key (for example `rules`) is rejected
      with an error naming the job and the key.
- [x] `cargo xtask ci-container linux-glibc` passes on a clean
      checkout (run by the orchestrator; a test that needs podman and
      network is skipped with a message when either is missing).
- [x] A scratch repository whose job script runs `false` makes the
      command exit nonzero and the summary name the failing job.
- [x] The working tree is unchanged after a run: no files written into
      it by the container (checked by `git status --porcelain` before
      and after, in the scratch-repository test).
- [x] An unknown job name fails with the list of jobs in the file.
- [x] `cargo xtask` with no arguments lists `ci-container` in its
      usage.

## Execution notes

* **Crates:** xtask (new module `container.rs`, a line in `main.rs`'s
  dispatch and usage, tests in `xtask/tests/`).
* **Commands:** none (development tooling).
* **Depends on:** core/milestone-0 (xtask-ci).
* **Model:** sonnet.
