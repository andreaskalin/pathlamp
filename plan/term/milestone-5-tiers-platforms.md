# Milestone 5 — Tiers and platforms

Goal: work on old terminals and on platforms other than Linux, to the
levels set in `docs/architecture.md`'s support-tier and platform
tables.

Phase: 4
Depends on: term/milestone-2, term/milestone-3, term/milestone-4.

Demo:
```
codeless README.md | head            # not a terminal: plain output
TERM=dumb codeless README.md         # the same
TERM=vt100 codeless README.md        # mono, ASCII glyphs, keyboard only
```

⚠️ Andreas chooses how macOS and Windows are tested: a public mirror
on GitHub under his private account, or GitLab's programme for open
source projects (decision D3). There is no Mac for a runner of our
own.

⚠️ Windows is best-effort: it must build and pass a smoke test, not
more.

## Design notes (apply to all stories)

* Tier D: when standard output is not a terminal or `TERM=dumb`,
  behave like `cat` with rendering, no interaction.
* Tier C: Linux console and vt100 class. 16 colours or mono, ASCII or
  basic glyphs, keyboard only, no clipboard or hyperlinks. The Linux
  console maps 256 and 24-bit colour to 16 and simulates italic and
  underline with colour.
* Behaviour on real vt100 hardware is not verified in the research.
  The tests use `TERM=vt100` in the harness and assert on the bytes
  sent: no colour sequences, no mouse modes, no OSC.
* Windows: no SIGTSTP, so the suspend command reports that it is
  unavailable. The control socket is a named pipe; the `interprocess`
  crate (0BSD OR Apache-2.0) abstracts both.
* Multiplexer smoke jobs run the binary inside zellij and tmux in CI
  and assert on the captured screen.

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

## Known gaps

* **Mouse through a multiplexer is not tested** (multiplexer-smoke, as
  built 2026-10-27): tmux cannot inject a mouse event into a detached
  session (`send-keys -M` only replays a client's own event), and in
  zellij mouse bytes reach the pane only with mouse mode on and
  zellij's own translation. Andreas's demos are the check.

## Stories

* [x] [Plain output when not a terminal](milestone-5-tiers-platforms/tier-d.md) — 2 pts
* [x] [Old terminals](milestone-5-tiers-platforms/tier-c.md) — 6 pts
* [x] [zellij and tmux smoke tests](milestone-5-tiers-platforms/multiplexer-smoke.md) — 6 pts
* [ ] [macOS](milestone-5-tiers-platforms/macos.md) — 5 pts
* [ ] [Windows, best effort](milestone-5-tiers-platforms/windows.md) — 4 pts
* [ ] [The control socket as a named pipe on Windows](milestone-5-tiers-platforms/windows-pipe.md) — 4 pts

Total: 27 pts

## Milestone end (partial: tier-d, tier-c, multiplexer-smoke)

* **Mutants (2026-10-27):** 22 mutants on the lines today's term 5
  commits changed: 17 caught, 2 unviable, 3 missed by the mutated
  crate's own tests. `lifecycle::entered` (2) is caught by the
  `codeless` crate's clip tests; the broken-pipe guard of `exit_code`
  is killed by a new test (any other output error, to `/dev/full`, is
  status 1). No gap.
* **Open:** macos, windows, windows-pipe wait on P71; the demo waits
  for Andreas.
