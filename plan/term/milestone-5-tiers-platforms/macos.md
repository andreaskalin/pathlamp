# macOS

As a reader
I want pathlamp to work correctly on macOS, including when its input
is piped
so that the same binary is first-class on my Mac, not just on Linux.

## Refinement

* macOS aarch64 is first-class per `architecture.md`'s platform table:
  tested in CI, not merely best-effort. This story adds the CI job and
  closes the macOS-specific gaps already flagged, rather than
  introducing new platform code outside `pathlamp-platform`.
* Exercises the `tty-input` caveat on real macOS CI: `/dev/tty` cannot
  be polled with `kqueue` (crossterm #500, mio #1377, `[V]` issue
  titles), and `poll(Duration::ZERO)` can incorrectly return false
  (crossterm #839, `[V]` issue title only, behaviour itself
  unverified). `tty-input` already uses `use-dev-tty`; this story adds
  the macOS CI harness run that actually proves keys still work with
  piped stdin on this platform, turning that story's deferred caveat
  into a tested fact.
* `pbcopy` is exercised here as `native-clipboard`'s macOS backend: CI
  confirms `clip.copy` under policy `native` invokes `pbcopy`
  correctly on macOS, since `native-clipboard`'s own tests only cover
  the Linux commands.
* No new platform abstraction is introduced: any macOS-specific code
  needed lives in `pathlamp-platform`'s `tty` and `clipboard` modules, consistent
  with the isolation rule that all `cfg(unix)`/`cfg(windows)` code
  stays inside `pathlamp-platform`.
* This CI job depends on decision D3 (hosted macOS runners), noted as
  a milestone-level ⚠️; if D3 is not yet resolved when this story is
  picked up, that blocks the CI wiring specifically, not the
  underlying code, which can still be written and covered by
  non-macOS-specific harness tests in the meantime.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The platform crate already knows macOS: `dirs.rs` (`$TMPDIR` for
    the runtime directory, `~/Library/Caches` for the cache, through
    `cfg!(target_os = "macos")` constants), `clipboard.rs`
    (`Os::MacOs` from `current_os()`, `candidates` gives `pbcopy`
    alone, `resolve` treats macOS as having a clipboard without a
    `DISPLAY`), `ipc.rs` (`MAX_PATH_LEN` from `sockaddr_un`, 103 on
    macOS). `notify` is built with `macos_kqueue`, no framework
    linked. `Cargo.lock` holds the macOS dependencies already
    (`cargo metadata` resolves every platform; `THIRD-PARTY.md` lists
    them).
  * The input reader does not poll: `pathlamp_term::input::Reader`
    reads `/dev/tty` with blocking reads on a thread (P35), so the
    crossterm #500 / mio #1377 caveat does not apply to the viewer;
    crossterm's `use-dev-tty` reader is only used by the debug hook
    `--debug-hold`. The workspace `Cargo.toml` comment says so and
    marks #839 unverified.
  * The native-clipboard tests: `crates/pathlamp-platform/tests/clipboard_native.rs`
    and `crates/pathlamp/tests/clip_native.rs` (`#![cfg(unix)]`), which
    substitute a script for the program found on `PATH`; the same
    substitution works for `pbcopy` on macOS, and the pure
    `candidates(Os::MacOs)` test runs everywhere already.
* **What the story got wrong or left open.**
  * **Where the job runs is the milestone's ⚠️** (question 1). Checked
    on 2026-10-18: GitLab's hosted macOS runners
    (`saas-macos-medium-m1`, images `macos-15-xcode-16`,
    `macos-26-xcode-26`) are in beta and "available for open source
    programs and customers in Premium and Ultimate plans", not the
    Free tier; GitHub-hosted `macos-latest`, `macos-14`, `macos-15`
    and `macos-26` are Apple silicon and free for public repositories.
    The job is a few lines either way (`cargo xtask ci`, with
    `cargo-deny` installed), but a GitLab job needs `tags:` and
    `image:`, keys `xtask ci-container` rejects today, so `container.rs`
    learns to skip jobs with `tags` (it cannot run them); a GitHub job
    is a `.github/workflows/platforms.yml` the container runner never
    reads.
  * **What can go ahead without the decision**: a cross-check from
    Linux. `cargo check --workspace --all-targets --target
    aarch64-apple-darwin` needs only `rustup target add` (no linking,
    no SDK) and catches every `cfg(target_os = "macos")` compile error,
    the libc constants and the kqueue feature included. It goes into
    the `linux-glibc` job, with the target in `rust-toolchain.toml`'s
    `targets` (question 2). The Windows story adds its target the same
    way; whichever lands first adds the step.
  * **The harness on a BSD pseudo-terminal is the risk**, not the
    reader. `tty::pty_line_discipline`, `set_pty_line_discipline` and
    `pty_foreground_process_group` call `tcgetattr`, `tcsetattr` and
    `tcgetpgrp` on the PTY *master*, which Linux answers for the slave;
    the code says "other Unix systems are untested". If macOS refuses
    them, every harness test that reads `modes()`, `set_cooked()` or
    `signal_foreground()` fails, and the harness must keep a descriptor
    on the slave for those calls (`portable-pty` gives the master fd
    only) or get them another way. The story owns the fix; if it does
    not fit the points, it stops and splits (the suite with the
    affected tests ignored on macOS by name, then the harness).
    Likewise `runtime_dir` on the runner: `$TMPDIR` is set and private
    on macOS; a socket path over 103 bytes is `PathTooLong`, so the
    harness's temporary homes must stay short.
  * **The #839 criterion** verifies nothing pathlamp depends on any
    more; it becomes: the `Cargo.toml` comment is updated to say what
    the macOS run showed for the debug hook, or that the hook was not
    exercised.
  * `pbcopy` is "exercised" by the existing substitution tests running
    on macOS (they find `pbcopy` first in `candidates`); no new test
    shape is needed, one assertion that the chosen backend is `pbcopy`
    there.
* **Files touched:** `.gitlab-ci.yml` (the cross-check step; the macOS
  job if GitLab) or `.github/workflows/platforms.yml` (new, if
  GitHub), `rust-toolchain.toml`, `xtask/src/container.rs` (skip
  tagged jobs), `crates/pathlamp-platform/src/tty.rs` and
  `crates/pathlamp-ptytest/src/lib.rs` if the PTY ioctls need the
  slave, `Cargo.toml` (the comment), `crates/pathlamp-platform/tests/clipboard_native.rs`
  (the `pbcopy` assertion), `docs/architecture.md`'s platform table
  only if Andreas downgrades macOS (his call, not the story's).
* **Split roles:** none.
* **Points 3 → 5**: the cross-check is cheap, the whole suite on a
  machine nobody can touch is not; every failure costs a pipeline.
* **Model:** sonnet; opus if the harness needs the slave descriptor.

## Adjusted for GitHub (2026-12-13)

* The repository and CI moved to GitHub (P93 in `docs/decisions.md`,
  release 2's [github-move](../../release/milestone-2-packaging/github-move.md)),
  so question 1 is answered: the `macos` job of
  `.github/workflows/ci.yml` runs `cargo xtask ci` on `macos-latest`
  (Apple silicon) on every push, with `cargo-deny` installed. This
  story makes that job pass (or takes over the bug stories its first
  runs filed) instead of adding one.
* The cross-check step goes into the workflow's `linux-glibc` job.
  Where the section above names the earlier CI file or
  `.github/workflows/platforms.yml`, read `.github/workflows/ci.yml`.
* `xtask ci-container` needs no change: it reads the same workflow
  and leaves out every job without a `container:`, the macOS job
  among them.

## Taken over 2026-12-15 (GitHub run 49486903909)

* `crates/pathlamp/tests/file_list.rs`
  `back_to_the_list_then_down_and_enter_opens_the_second_file`: after
  release 2 macos-tests-second-pass made the test wait for each key,
  the macOS job fails at "the cursor never reached b.txt" (line 185):
  `j` sent after `H` never moves the cursor there, never on Linux. The
  PTY harness's key delivery on macOS (or a key read across the
  return to the list) is this story's to find.
* The run's other 22 failing executables on macOS are the ones sorted
  in this milestone's notes (watchers: changes-on-macos; clipboard
  without `pbcopy` on the runner; budgets on a slower runner; the
  harness, tier C, user_foreground).

## Split (2026-12-16)

GitHub run 49739070710 left 13 failing executables on macOS. The
causes became their own stories, before this one: macos-clipboard-tests
(this story's pbcopy criterion), macos-short-temp-paths,
macos-pty-harness (this story's `file_list` test of 2026-12-15),
macos-kill-group, macos-format-budget; the watcher and lock file are
release 2's unwatched-on-macos and socket-at-lock-file-macos. What
stays here: the Linux cross-check, the piped-stdin key test, the
`Cargo.toml` comment, `xtask ci-container`, and the job passing with
`continue-on-error` removed. Points 5 → 3.

## Acceptance criteria

- [x] The Linux CI job type-checks the workspace for macOS:
      `cargo check --workspace --all-targets --target
      aarch64-apple-darwin`, the target listed in
      `rust-toolchain.toml`; it passes.
- [x] The macOS aarch64 CI job (`macos` in `.github/workflows/ci.yml`) runs
      `cargo xtask ci`, the whole suite with the `pathlamp-ptytest`
      harness tests, and passes; no manual step beyond what the Linux
      job needs (`rustup toolchain install`, `cargo-deny`).
- [x] The macOS job includes the piped-stdin key test from `tty-input`
      (`echo body | pathlamp -`, then a key), and it passes there.
- [x] On macOS the native clipboard's chosen backend is `pbcopy` and
      `clip.copy` under policy `native` runs it with the text on its
      standard input, through the existing substituted-script tests,
      which pass on the runner.
- [x] The crossterm #500/#839 comment in the workspace `Cargo.toml`
      states what the macOS run showed for the debug hook, or that it
      was not exercised, and that the viewer's reader never polls.
- [x] `xtask ci-container` still runs the Linux container jobs and
      leaves out the macOS job, which has no `container:`.

## Execution notes

* **Crates:** pathlamp-platform (tty, clipboard), pathlamp-ptytest
  (if the PTY ioctls need the slave), xtask (container.rs).
* **Commands:** clip.copy (pbcopy backend).
* **Depends on:** term/milestone-1 (tty-input), term/milestone-3
  (native-clipboard); release 2's github-move (the macOS job).
* **Points:** 3 (5 before the split of 2026-12-16).
* **Model:** sonnet.

## Local parts (2026-12-16)

* Criterion 1: `aarch64-apple-darwin` in `rust-toolchain.toml`; the
  `linux-glibc` job runs `cargo check --workspace --all-targets
  --no-default-features --target aarch64-apple-darwin` (no default
  features: the grammars compile C); it passes locally (11 s).
  `xtask/tests/workflow.rs` pins it.
* Criterion 3: the piped-stdin tests are
  `crates/pathlamp/tests/lifecycle.rs`
  `q_quits_when_standard_input_is_a_finished_pipe` and
  `…_a_pipe_that_stays_open`; the macos job runs them (whole suite).
* Criterion 6: `parse_jobs` leaves out a job without `container:`
  (unit test `a_job_without_a_container_is_left_out`).
* Waiting: criteria 2, 4, 5 and removing `continue-on-error` need the
  macOS job's run with every split story merged.
* **Found 2026-12-16 (run 49870571942):** the cross-check `cargo check`
  does not deny warnings, so an import unused only on macOS passed it
  and failed the macOS job's clippy. Make the Linux job's cross-check
  `cargo clippy --workspace --all-targets --no-default-features
  --target aarch64-apple-darwin -- -D warnings` (it is clean now).

## Verified (2026-12-17)

GitHub run 50023628626 on `main` (4fc96070): the `macos` job passes
`cargo xtask ci` whole, with the ptytest harness tests; the piped-stdin
key test is `crates/pathlamp/tests/lifecycle.rs`
`q_quits_when_standard_input_is_a_finished_pipe` (passed); the clipboard
tests `clip_native` (pbcopy first) passed. The `Cargo.toml` #839
comment now says the debug hook's tests pass on the runner, and
`continue-on-error` is removed from the job (so a macOS failure fails
the run and blocks a release). Ticked.
