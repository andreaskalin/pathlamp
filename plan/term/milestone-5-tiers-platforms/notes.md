# Milestone 5 — Tiers and platforms: notes

Working notes of [the milestone](../milestone-5-tiers-platforms.md): adjustment
reports against the code, review findings and milestone-end results,
moved here on 2026-11-08 so that the milestone file stays an index.
Each story file carries its own adjustments.

## Adjusted (2026-10-18, against the code)

Each story carries its own section. What applies to the milestone:

* **The design notes, corrected.** Tier D exists (markdown 4's
  render-ansi and the viewer's gate `render::stdout_is_interactive`);
  tier-d is two tests and a broken-pipe exit. Tier C's capabilities,
  cascade, glyphs, mouse gate and `query::asks` exist; what does not
  honour `Caps` is the lifecycle (alternate screen and bracketed paste
  always written), the frame's named colours (`38;5;n` through
  crossterm, where `codeless render` writes `30`–`37`) and `clip.copy`
  (OSC 52 whatever the terminal). The Linux console's own colour
  mapping is the console's; codeless only has to write 16-colour
  parameters there. The `interprocess` note holds and moves to
  windows-pipe, as a Windows-only dependency. There is no viewer on
  Windows and none is built here: Windows gets tier D, `run`, headless
  and `ctl`, and an honest refusal from `codeless FILE`. The
  multiplexer jobs are one job, `multiplexer-smoke`, driving tmux
  (detached, `send-keys`, `capture-pane`, `show-buffer`) and zellij (a
  client hosted by `codeless-ptytest`, `zellij action` from outside);
  zellij is in no Debian suite, so the job downloads a pinned release
  with its checksum.
* **The ⚠️ lines, checked on 2026-10-18.** GitLab's hosted macOS
  runners are beta and for "open source programs and customers in
  Premium and Ultimate plans"; its hosted Windows runners
  (`saas-windows-medium-amd64`, Windows 2022, no Rust preinstalled)
  are beta on the Free tier as well. GitHub-hosted `macos-latest`
  (Apple silicon) and `windows-latest` are free and unlimited for
  public repositories. A job is a few lines on either host, since
  everything is `cargo xtask ...`; `xtask ci-container` must learn to
  skip a GitLab job it cannot run (`tags`) and never reads a GitHub
  workflow. Whatever the choice, `cargo check --target
  aarch64-apple-darwin` and `--target x86_64-pc-windows-msvc` from
  the Linux job catch the compile errors of both platforms today
  without any runner.
* **Waves** (no file edited by two stories in one wave).
  * Wave 1, in parallel worktrees: tier-d (`crates/codeless/src/main.rs`,
    `tests/render.rs`), tier-c (`codeless-term`'s `lifecycle.rs`,
    `frame.rs`, `sgr.rs`, `caps.rs`; `crates/codeless/src/viewer.rs`,
    `clip_commands.rs`; new `tests/tier_c.rs`), multiplexer-smoke
    (`tests/mux_smoke.rs`, `xtask/src/main.rs`, `container.rs`,
    `.gitlab-ci.yml`). tier-d and tier-c both touch `crates/codeless`
    but different files; tier-d's `main.rs` change is the exit path
    only.
  * Wave 2: macos (`.gitlab-ci.yml` or a workflow file,
    `rust-toolchain.toml`, `container.rs`, the harness and `tty.rs` if
    the BSD PTY ioctls need the slave, `Cargo.toml`'s comment).
  * Wave 3: windows (`main.rs`'s refusal, `xtask/src/smoke.rs`, the
    CI file, `rust-toolchain.toml`, `signals.rs`), after macos because
    both edit the CI file and the toolchain targets; the cross-check
    step is added by whichever lands first.
  * Wave 4: windows-pipe (`ipc.rs`, `dirs.rs`, `codeless-rpc`,
    `Cargo.toml`, `THIRD-PARTY.md`, `xtask/src/smoke.rs`), after
    windows, whose job and sub-task it needs.
* **Blocked by Andreas (question 1):** the macOS job and the Windows
  job, so macos's second criterion, windows's second, and all of
  windows-pipe (its code can be written but only the runner can prove
  it). **Not blocked:** tier-d, tier-c, multiplexer-smoke, the
  cross-check steps and the Windows refusal message (macos and windows
  can start on those and finish when the job exists). Questions 3 to
  9 and 11 are defaults the orchestrator can dispatch on; 10 touches a
  contract cell.
* **Split roles:** none of the six (no sanitising, no source mapping,
  no main-loop change; the lifecycle's restore routine is not in the
  list and is opus's).
* **Contracts.** No command, namespace, parameter or crate dependency
  is added. Two cells change, by the orchestrator: `clip.copy`'s
  errors in `command-signatures.md` gain 1004
  `clip.osc52_unsupported` (tier-c, question 7), and the "Socket path"
  row of `command-api.md` gains a Windows cell (windows-pipe,
  question 10). The platform table of `architecture.md` is unchanged
  unless Andreas downgrades macOS (question 1, option D).
* **Decided by Andreas on 2026-10-25: 2–12 as recommended; 1 is still open (P71 in `docs/decisions.md`): the macOS and Windows jobs wait.**
* **2026-10-31, question 1:** Andreas plans GitLab's programme for open
  source projects (option b), not soon: other work comes first. The
  macOS and Windows jobs keep waiting; the cross-compile check from
  the Linux job does not.

* **Open questions for Andreas** (recommended defaults in brackets):
  1. **How macOS and Windows are tested** (the ⚠️; D3). Options:
     (A) a public mirror on GitHub under the private account, filled
     by GitLab push mirroring, with one workflow running
     `macos-latest` and `windows-latest`: free, no application, works
     today, results outside GitLab's pipeline; the customer account is
     never used. (B) GitLab for Open Source: apply (MIT, public,
     non-commercial qualify; yearly renewal), then macOS runners in
     the same pipeline, in beta; Windows on GitLab's Free tier either
     way. (C) Windows on GitLab now, macOS by B with A as the fallback
     if the application is slow or refused. (D) no macOS runner:
     downgrade macOS to "best effort: builds", a change of the platform
     table, with the cross-check as the only proof. [C: GitLab first,
     as Andreas usually hosts there; the Windows job is dispatched at
     once, the macOS job when B answers, A if that takes longer than
     the milestone.]
  2. `cargo check --workspace --all-targets` for `aarch64-apple-darwin`
     and `x86_64-pc-windows-msvc` in the `linux-glibc` job, both
     targets in `rust-toolchain.toml` [yes; it needs no runner].
  3. Tier D ends with status 0 and nothing on standard error when the
     reader closes the pipe (`| head`), instead of today's silent 1
     [yes].
  4. No `tier` field in `Caps` or `term.caps`; `stdout_is_interactive`
     stays the one gate for tier D [yes].
  5. `lifecycle` honours `caps.alternate_screen` and
     `caps.bracketed_paste`, set before `enter` as `mouse::allow` is,
     so `TERM=vt100`, `linux` and an unset `TERM` get neither; without
     the alternate screen `leave` leaves what is drawn and puts the
     cursor on the last row, as `less -X` does; release 1's pager-mode
     wires the option `term.alternate_screen` on top [yes].
  6. The frame writes named colours as `30`–`37` / `90`–`97` through
     `sgr.rs`'s builder, one SGR writer for the screen and the
     renderer; `38;5;n` only at depth 256 [yes].
  7. The console class (`linux`, `ansi`, `vt*`) and `dumb` say *no* to
     OSC 52 and OSC 8 from the environment (source `env`), and
     `clip.copy` refuses the OSC 52 leg with 1004
     `clip.osc52_unsupported` only when `caps.osc52` is false with
     source `env`; false by default (xterm, tmux) keeps sending [yes;
     one new cell in the signatures table].
  8. The multiplexer tests are ignored tests in
     `crates/codeless/tests/mux_smoke.rs`, run by `cargo xtask
     mux-smoke`, which fails when tmux or zellij is missing or not
     the pinned version; a job `multiplexer-smoke` installs tmux from
     Debian and zellij from one pinned release tarball with its sha256;
     `cargo xtask ci` is unchanged [yes]. The zellij pin [0.45.1, the
     version on the remote, unless Andreas runs a later one now].
  9. `codeless FILE` on a Windows console refuses with one line naming
     `codeless render` and `serve --headless` (status 1); the Windows
     viewer goes to the backlog [yes].
  10. The named pipe comes from `interprocess`, a Windows-only
      dependency of `codeless-platform`, not hand-written
      `windows-sys`; the pipe is
      `\\.\pipe\codeless-<USERNAME>\<session>.sock` through
      `dirs::runtime_dir()`, and the Windows cell of the "Socket path"
      row is the orchestrator's [yes].
  11. The Windows job runs `cargo build --workspace --all-targets` and
      the new `cargo xtask smoke`, not `cargo xtask ci`; the macOS job
      runs `cargo xtask ci`, the whole suite [yes].
  12. If the harness's PTY ioctls (`tcgetattr` on the master) fail on
      macOS, the macos story fixes the harness within its points, else
      stops and splits (suite with those tests ignored on macOS by
      name; then the harness) [yes].
  Only 1 blocks dispatch, and only the two platform jobs; 10 is
  windows-pipe's and 7 tier-c's; the rest are defaults.
* **Points 21 → 27**: tier-d 3 → 2, tier-c 5 → 6, multiplexer-smoke
  5 → 6, macos 3 → 5, windows 5 → 4 + windows-pipe 4 (new, split).
  Models: opus for tier-c, multiplexer-smoke and windows-pipe; sonnet
  for tier-d, macos and windows.

## Milestone end (partial: tier-d, tier-c, multiplexer-smoke)

* **Mutants (2026-10-27):** 22 mutants on the lines today's term 5
  commits changed: 17 caught, 2 unviable, 3 missed by the mutated
  crate's own tests. `lifecycle::entered` (2) is caught by the
  `codeless` crate's clip tests; the broken-pipe guard of `exit_code`
  is killed by a new test (any other output error, to `/dev/full`, is
  status 1). No gap.
* **Open:** macos, windows, windows-pipe wait on P71; the demo waits
  for Andreas.

## GitHub run 49141697471 (2026-12-13): what fails on macOS and Windows

The evening run after release 2's github-move fixes. The `macos` and
`windows` jobs run `continue-on-error`. Below, their failures sorted
by cause, and where each cause is planned.

**macOS: 32 test executables failed, about 80 tests.**

* **The watcher (most of them).** kqueue cannot watch a tree:
  `changes`, `changes_edges`, `changes_watch`, `reload`,
  `reload_watch`, `reload_watch_set`, `follow_mode`, `status_follow`,
  the five `pathlamp-fs` watch executables, `user_commands`
  (`user.changes`, `user.follow`). Error 1004
  `changes.unwatchable`, or timeouts waiting for an event. Planned:
  release 2's changes-on-macos (waits for Andreas's choice of
  watcher).
* **The native clipboard.** `clip_native`, `clip_both` and the
  `run` tests that copy: `clip.native_missing`, "no native clipboard
  program found on PATH (looked for pbcopy)". The tests' substitute
  script is not found as `pbcopy`. Planned: [macos](macos.md), its
  `pbcopy` criterion.
* **The PTY harness.** Tests that wait for a screen time out after
  20 s (`ctrl_c_typed_to_the_program_ends_it_and_pathlamp_runs_on`
  and four others in `user_foreground`), `tier_c` cannot find its
  session, and `the_child_sees_exactly_the_documented_environment`
  sees a `HOME` that is not a directory. This is the risk macos.md's
  adjustment names (the PTY ioctls on the master). Planned:
  [macos](macos.md).
* **Wrong assumptions in the tests:** `/var` versus `/private/var`,
  `setsid`, `/bin/true`, BSD `man`, a socket path over 103 bytes.
  Planned: [macos-test-assumptions](macos-test-assumptions.md) (new,
  3 points).
* `startup_budget` and
  `ctl_wait_on_a_slow_filter_is_1005_user_timeout_within_a_second…`
  also failed. They are probably timing on a slow runner. Look again
  after the stories above; if they still fail, they become bug stories.

**Windows: 108 test executables failed.** Almost everything that
starts a server or a terminal fails. The causes are known gaps, not
new bugs: `/bin/sh` is started by path (CreateProcessW), the PTY
harness times out, "runtime directories are not supported" (no named
pipe yet), and paths are compared without the `\\?\` prefix. Question
11 in the adjustment above already decided this: the Windows job runs
`cargo build --workspace --all-targets` and `cargo xtask smoke`, not
the whole suite. Planned: [windows](windows.md), which switches the
job, and [windows-pipe](windows-pipe.md). No new story. The
`windows` job's comment in `.github/workflows/ci.yml` now names
windows.md.

## GitHub run 49739070710 (2026-12-16): macOS after changes-on-macos

13 test executables fail (22 in run 49486903909). Sorted:

* **Watcher:** `changes_edges`, `tree_watch_unwatched` (no reason for
  an unreadable directory under FSEvents): release 2's
  unwatched-on-macos.
* **Lock file:** `ipc_lock` `a_socket_file_at_the_lock_file_is_no_lock_file`
  (`EOPNOTSUPP` opening a socket): release 2's socket-at-lock-file-macos.
* **Clipboard** (`clip_native` 11, `clip_both` 4, `tier_c`'s
  `clip_copy_both_ways…`): the substituted `xclip`/`xsel`/`wl-copy`
  scripts are Linux's; on macOS `pbcopy` is chosen. [macos](macos.md)'s
  pbcopy criterion.
* **PTY harness:** `user_foreground` 5, `pathlamp-ptytest harness` 2
  (`the_child_sees_exactly_the_documented_environment`,
  `harnesses_spawn_concurrently…`: "failed to openpty: -6"),
  `tier_c`'s `the_same_keys_leave_the_cursor…`, `file_list`'s
  `back_to_the_list…`, `toc`'s `collapsing_hides…`: [macos](macos.md).
* **Process group:** `pathlamp-platform spawn_run`
  `kill_group_ends_the_program_and_the_child_it_forked`: new, not yet
  read.
* **Budgets on a slower runner:** `startup_budget`
  (`the_conditions_are_printed…`), `format_budget`
  (`the_turns_of_formatting_an_indented_file_of_24_mib…`).

macos.md (5 pts) carries the clipboard, the harness and the rest; it
is split when it is adjusted.
