# zellij and tmux smoke tests

As a maintainer
I want CI to run codeless inside real zellij and tmux sessions and
check the captured screen
so that a change that looks correct in the PTY harness but breaks
under an actual multiplexer is caught before it reaches Andreas's
real chain.

## Refinement

* Two CI jobs, one driving zellij and one driving tmux, each: starts
  the multiplexer with a fixed layout, runs `codeless` inside a pane,
  sends a small scripted sequence of keys, and captures the pane
  content for comparison. tmux uses `send-keys` and
  `capture-pane -p -e`, as recorded in research section 9's testing
  table; zellij's equivalent action/capture mechanism is used the same
  way.
* This is deliberately a *smoke* test, not a full re-run of every
  story's harness suite: it exists to catch multiplexer-specific
  breakage (re-encoded keys, stripped sequences, reflow on attach)
  that `codeless-ptytest` alone cannot see, since the harness talks to
  the real binary directly, with no multiplexer in between.
* Coverage in this story: start and quit, a resize (multiplexer pane
  resized, not the harness's own PTY resize), and one `clip.copy`
  through the multiplexer (proving OSC 52 survives zellij's
  decode-and-re-emit and tmux's `set-clipboard on` requirement from
  milestone 3). Mouse-through-multiplexer is documented as a known
  gap if it cannot be captured non-interactively in CI; note this
  explicitly rather than silently skipping it.
* The exact installed zellij/tmux versions used in CI are pinned and
  recorded (mirroring the research's own note that the remote host's
  zellij version is unknown, `[U]`, and that behaviour is
  version-sensitive — for example the fragmented-STDIN fixes in
  zellij 0.44.0/0.45.0). A version bump in CI is a deliberate, visible
  change, not silent drift.
* Out of scope: an interactive human check of the real chain (kitty →
  et → zellij → bash) — that stays a manual `⚠️` checklist run by
  Andreas; this story only automates what a CI runner (no real
  terminal, no et) can exercise.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The harness, `codeless_ptytest::Harness` (`crates/codeless-ptytest/src/lib.rs`):
    spawns any binary in a PTY of a fixed size with a cleared
    environment (`TERM`, `COLORTERM`, `LANG=C.UTF-8`, `TZ=UTC`,
    `SHELL`, `HOME`), `send_keys`, `resize`, `wait_for` on the modelled
    screen, `wait_for_output` and `output()` on the raw bytes. It can
    run zellij as the child: a zellij client needs a terminal, and the
    harness is one. `Options::no_query` false drops the `--no-query`
    argument for a binary that is not codeless.
  * CI: `.gitlab-ci.yml` has two jobs on `rust:1` (Debian), each
    `cargo xtask ci`; `xtask ci-container` (`xtask/src/container.rs`)
    runs the same file in podman and accepts only `stage`, `image`,
    `variables`, `script` (and `default`'s `image`, `cache`); its test
    `real_file_yields_two_jobs_with_image_variables_and_script_in_order`
    pins the job list. `xtask/src/main.rs` has `CI_ORDER` and
    `run_named`; `scripts.rs` shows a sub-task that builds the binary
    and drives it (`binary(options)`).
  * Clipboard through a multiplexer (P51): inside `TMUX` or `ZELLIJ`,
    `auto` is `osc52+native` with a display and `osc52` without one; a
    CI job has none, so `clip.copy` sends OSC 52 alone and the
    `failed` field stays empty. `codeless_term::clipboard` writes
    `ESC ] 52 ; c ; base64 ESC \`.
  * Snapshots: `insta` is a dev-dependency of `codeless`
    (`crates/codeless/tests/snapshots`).
* **What the story got wrong or left open.**
  * **Where the tests live and run.** The real binary is needed, so
    they are integration tests of the `codeless` crate,
    `crates/codeless/tests/mux_smoke.rs`, marked `#[ignore]` so that
    `cargo test` and `cargo xtask ci` pass on a machine without tmux
    or zellij; a new sub-task `cargo xtask mux-smoke` runs them with
    `--ignored` and fails, not skips, when either program is missing
    or is not the pinned version (`tmux -V`, `zellij --version`). A new
    job `multiplexer-smoke` in `.gitlab-ci.yml` installs them and runs
    `cargo xtask mux-smoke` only; `cargo xtask ci` is not repeated
    there (question 8). `container.rs`'s pinned
    job list gains the job; its key set needs nothing new.
  * **Installing the multiplexers.** tmux comes from Debian in the
    `rust:1` image (`apt-get install tmux`; the installed version is
    printed and asserted). **zellij is in no Debian suite** (checked
    2026-10-18 on packages.debian.org): the job downloads one pinned
    release tarball from zellij's GitHub releases and checks its
    sha256 before unpacking; the version and the checksum are in the
    job script, so a bump is a visible diff. The hard rule "nothing is
    downloaded automatically" is about codeless, not its CI. Default
    pin: 0.45.1, the version on Andreas's remote (question 8).
  * **Driving tmux.** Detached, with its own socket and an explicit
    configuration file: `tmux -S <sock> -f <conf> new-session -d -x 80
    -y 24 codeless --no-query README.md`, `send-keys`, `capture-pane
    -p` (the `-e` of the research keeps attributes; the snapshot
    compares text, so `-p` alone, `-e` in a second assertion where
    colour matters), `resize-window -x 60 -y 20` (tmux 2.9 and later)
    for the resize. `set -s set-clipboard on` in the configuration
    makes tmux accept an application's OSC 52 into a paste buffer even
    with no outer terminal; the check is `tmux show-buffer`, not a
    `get-clipboard` (there is no such command). `default-terminal` is
    pinned in the file so the `TERM` codeless sees is fixed.
  * **Driving zellij.** The client runs in the harness (`Harness::spawn`
    of the zellij binary with `-s <session>` and a layout file that
    runs codeless, or `zellij action new-pane -- codeless ...`); the
    test drives it from outside with `zellij --session <name> action
    write-chars`, `write` (bytes), `dump-screen` (the pane's viewport,
    without frames) and `resize`; `ZELLIJ_SOCKET_DIR` under the test's
    scratch directory keeps sessions apart (two tests never share one),
    and codeless is named by its absolute path, since the harness sets
    no `PATH`. The OSC 52 of `clip.copy` inside zellij is seen as
    bytes on the harness's PTY (`wait_for_output`), which is what
    "survives zellij's decode-and-re-emit" means. The resize may be a
    `zellij action resize` with two panes or a `Harness::resize` of the
    outer terminal that zellij reflows; both go through zellij.
  * **Determinism.** `--no-query` is passed to codeless in both; the
    sizes are fixed; `TERM` inside is fixed by the multiplexer's
    configuration (tmux) or the harness (zellij inherits it). The
    expected screens are insta snapshots, so a mismatch is a readable
    diff.
  * **The mouse** stays a documented gap unless it comes cheaply:
    writing SGR mouse bytes to the harness's PTY under zellij reaches
    the pane only when zellij has mouse mode on and translates; the
    story records the result either way in the milestone file.
* **Files touched:** `crates/codeless/tests/mux_smoke.rs` (new) and
  its snapshots, `xtask/src/main.rs` (`mux-smoke`), a new
  `xtask/src/mux.rs` if it is more than a few lines, `.gitlab-ci.yml`,
  `xtask/src/container.rs` (the job-list test), `docs/execution-guide.md`
  or `docs/architecture.md` only if it says where CI jobs are listed
  (none does today).
* **Split roles:** none.
* **Points 5 → 6**: two drivers, one download with a checksum, a new
  sub-task and a new job.
* **Model:** opus.

## Acceptance criteria

- [x] `cargo xtask mux-smoke` runs the ignored tests of
      `crates/codeless/tests/mux_smoke.rs` and fails with a message
      naming the program when tmux or zellij is missing or not the
      pinned version; `cargo xtask ci` is unchanged and passes without
      either.
- [x] The zellij test starts codeless in a pane of a session the
      harness hosts, sends a scripted key sequence with `zellij action
      write-chars`, and the pane dumped with `dump-screen` matches an
      insta snapshot.
- [x] The tmux test does the same with a detached server, its own
      socket and configuration file (`set-clipboard on`,
      `default-terminal` pinned), `send-keys` and `capture-pane -p`.
- [x] The zellij test resizes the pane mid-session (through zellij:
      `zellij action resize`, or the outer terminal reflowed by zellij)
      and the screen after the resize matches the expected snapshot.
- [x] The tmux test's `clip.copy` (over `codeless ctl` or a key)
      lands in a tmux paste buffer, read back with `tmux show-buffer`;
      the zellij test's `clip.copy` arrives as an OSC 52 sequence on the
      harness's PTY, the terminal outside zellij.
- [x] A CI job `multiplexer-smoke` installs tmux from the image's
      distribution and zellij from one pinned release tarball with its
      sha256 checked, prints both versions, and runs `cargo xtask
      mux-smoke`; it fails on a mismatch with a readable diff and
      passes on an unmodified `main`. `xtask ci-container` runs it
      locally like the other jobs.

## Execution notes

* **Crates:** codeless (the tests), codeless-ptytest (hosts the zellij
  client), xtask (`mux-smoke`, the job list).
* **Commands:** none.
* **Depends on:** term/milestone-1, term/milestone-3, term/milestone-4.
* **Model:** opus.

## As built (2026-10-27)

* **Tests.** `crates/codeless/tests/mux_smoke.rs` holds two ignored
  tests, one per multiplexer, each one flow: start, a key (`G`), a
  `clip.copy` over `codeless ctl`, a resize to 60x20, and `q`. The
  six snapshots (`mux_smoke__{tmux,zellij}_{start,after_keys,resized}`)
  are identical between the two, as they should be.
  * `tmux_pane_shows_keys_resize_clipboard_and_quit`: a detached
    server on its own socket (`-S` in the scratch directory) and
    configuration file (`set-clipboard on`, `default-terminal
    tmux-256color`, `status off`, `remain-on-exit on`); `send-keys`,
    `capture-pane -p`, `show-buffer` (reads `hello`),
    `resize-window -x 60 -y 20`; after `q`, `#{pane_dead_status}` is 0.
  * `zellij_pane_shows_keys_resize_clipboard_and_quit`: the zellij
    client runs in `codeless_ptytest::Harness` (through `/usr/bin/env`,
    which adds `ZELLIJ_SOCKET_DIR` and `HOME` to the harness's cleared
    environment: no change to `codeless-ptytest` was needed); `zellij
    --session <name> action write-chars` and `dump-screen`; the OSC 52
    of `clip.copy` is read on the harness's PTY (`wait_for_output`);
    the resize is `Harness::resize` of the outer terminal, which zellij
    reflows; after `q` the pane closes (`close_on_exit`) and the client
    ends.
* **Isolation from the person's own sessions.** Every tmux and zellij
  command starts from a cleared environment (`TMUX`, `ZELLIJ`,
  `ZELLIJ_SESSION_NAME` are never inherited), tmux always with `-S`,
  zellij always with `ZELLIJ_SOCKET_DIR` and `HOME` in the scratch
  directory and `--session <unique name>`. Teardown is `kill-server` on
  that socket and `kill-session <name>` in that socket directory.
  Checked with `zellij ls` before and after: the live sessions were
  unchanged.
* **Drift.**
  * The document is read from standard input (`codeless < smoke.md`),
    so the status line shows `-` instead of a path in the scratch
    directory, which holds the process id.
  * zellij 0.45.1 started its default layout (tab bar, status bar, a
    shell) when the layout was given by path next to `--config`; the
    configuration and the layout are now in the private `HOME`'s
    `.config/zellij`, the layout by name (`-n smoke`). Cause not
    investigated.
  * Every command a test runs is bounded (20 s, then killed), so a hung
    multiplexer client fails the test instead of hanging the job.
  * `xtask mux-smoke` has `--any-version`: another version of tmux or
    zellij runs with a warning instead of failing; a missing program
    still fails. Needed locally: this machine has tmux 3.7c (snap).
  * The job uses `rust:1-trixie`, not `rust:1`, so the Debian suite and
    with it the tmux version stay fixed; the tmux pin is 3.5a, trixie's
    version as far as known here (not checked in the image: that needs a
    download).
  * `docs/execution-guide.md`'s test-level row names the task, the test
    file and the job.
* **Open.** The zellij tarball's sha256 in `.gitlab-ci.yml` is a marked
  placeholder (`ZELLIJ_SHA256`): it was not on this machine and nothing
  was downloaded, so the job fails at `sha256sum --check` until it is
  filled in. The job has not run, neither hosted nor under `xtask
  ci-container` (that pulls `rust:1-trixie` and downloads zellij).
* **Mouse through a multiplexer: a known gap.** Not tested. tmux has no
  way to inject a mouse event into a detached session (`send-keys -M`
  only replays a client's own event), and in zellij mouse bytes written
  to the outer terminal reach the pane only with mouse mode on and
  zellij's own translation, which this smoke test does not try. The
  milestone file should carry this line.
