# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-11-15, evening.

## Now

* Nothing runs. One story branch is open: **agent-hook-recipe** (ext
  4), in `../codeless-wt/agent-hook-recipe`, done and verified (ci,
  red 1 of 1) and waiting only for Andreas's check of Claude Code's
  hook payload (below); merge `main` into it before merging. The
  worktrees `stress-main` and `verify-main` are for checks.
* `main` is ahead of `origin/main` (GitLab) by the commits since
  `4fef9369`. Only Andreas pushes (`ssh-add` first, or
  `SSH_AUTH_SOCK= git push`).
* v0.1 is complete; phase 4 has 10 of 13 milestones (ext 2 and
  markdown 5 ticked 2026-11-15). Every open phase 4 story waits for
  Andreas: the name, the Windows checks, release builds, accounts,
  macOS and Windows testing.
* Phase 5 started: code 3 provider-interface, git 1 git-crate and
  blame-parser, ext 3 prompt-templates are merged. code 3, git 1,
  ext 3 and ext 4 were re-checked against the code; each has new
  questions (below) that block its next stories.

## Next (no answer from Andreas needed)

Nothing is left that needs no answer. With answers, in order:

1. git 1: commit-show (opus, split roles), then blame-view (split).
2. code 3: later-answers (opus) beside tags-provider (sonnet), then
   codegraph-provider (`cargo xtask stress` before merging it and
   later-answers), call-hierarchy, staleness.
3. ext 3: send-adapters (split: opus tests, sonnet code) beside
   nothing, then send-ui, then kitty-wezterm beside agent-recipe.
4. ext 4: tree-watcher (opus), then change-feed (split), follow-mode.
5. release 2: tree-search-file-size, hidden-tag-characters (split).

Each milestone's `notes.md`, "Re-checked 2026-11-15", has the order,
the file sets, and the contract rows the orchestrator writes before
which story.

## Waiting on Andreas

Questions, each with a recommended default in the file named; "take
the defaults" answers all of them:

* **code 3, 13-16** (`plan/code/milestone-3-external-indexes/notes.md`):
  13 a name tier 1 lacks while codegraph runs (keep 1001, `job` in its
  data); 14 `DO_NOT_TRACK=1` for codegraph; 15 no codegraph on
  Windows yet; 16 an unsorted `tags` file over 8 MiB gives no answer.
* **git 1, 7-8** (`plan/git/milestone-1-blame/notes.md`): 7 git runs
  programs a repository's own config names (git only when asked;
  `--no-ext-diff`, `--no-textconv`, `--no-show-signature`,
  `core.fsmonitor=false`); 8 64 MiB per git stream.
* **ext 3, 4-7** (`plan/ext/milestone-3-send-to-terminal/notes.md`):
  4 `zellij action paste`; 5 kitty only over a socket; 6 send to a
  target without bracketed paste anyway, warned in the docs; 7 tag
  characters U+FFFD in a send, `user.send dry=true`.
* **ext 4, 6-9** (`plan/ext/milestone-4-agent-follow/notes.md`): 6 a
  partly watchable tree goes on (`unwatched`); 7 no tree watching on
  macOS yet; 8 the mouse pauses following; 9 no on-screen sign yet.
* **Release 2**: tree-search-file-size (skip files over 64 MiB,
  counted, option `search.max_file_size`); hidden-tag-characters
  (U+FFFD, the England/Scotland/Wales flags lose their shape, or a
  marker naming the hidden text).

Checks and other answers:

* **Claude Code's `PostToolUse` payload** (merges agent-hook-recipe):
  the fields the script reads are in the branch's
  `docs/configuration.md`, "Following an agent".
* **Windows checks** (a VM, `cargo build --release` after VS Build
  Tools and rustup): `user.open_with path=a&calc.txt` opens the file,
  no calculator (windows-opener); `path=build.js` refused with 1003,
  opened with an `[open_with.js]` rule (windows-open-executables).
* **The project's name**: the plan's shortlist is pathlamp, linewalk,
  filelantern/textlantern; Andreas leaned to ghostwalk on 2026-11-14.
  Blocks the rename, publishing, release builds and packages.
* **Release builds' 11 questions**:
  `plan/release/milestone-2-packaging/release-builds.md`.
* **How macOS and Windows are tested** (P71 (1), D3): term 5.
* **Accounts**: crates.io (the private GitHub account, never
  `andreaskalin-rs`), the AUR, a Homebrew tap.
* **Checks on his setup** for ext 3: Claude Code's bracketed paste and
  trailing Enter, kitty remote control, `zellij action paste` on his
  host.
* **Small choices**: vi/emacs keys for marks and bookmarks; the file
  finder offering several matches (backlog).
* **Push** `main`.

## Known, not yet a story

* Possibly on macOS: notify's kqueue backend may miss an in-place
  write to an open file (reload watches the parent directory); found
  by reading notify 8.2.1 in ext 4's re-check, unconfirmed.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* One heavy check at a time per worktree, at most two building
  worktrees, never two stress or mutants runs at once, never a shared
  `CARGO_TARGET_DIR`. Check `df` before a wave (40–70 GB a worktree).
* `cargo xtask ci`, `red` and `stress` run the tests in a hostile home
  and remove it after; a binary test starts codeless through
  `crates/codeless/tests/common` (`codeless()`), never a bare `Command`.
* A failing `xtask red` keeps the run's output and proptest cases in
  `target/xtask-red-evidence/<sha>/`.
* inotify watches held elsewhere time file-watch tests out (a
  codegraph daemon runs for this repository). Merge `main` into a
  story branch, never rebase. A changed command runs `xtask docs`.
* Commit with explicit paths, never `git commit -a`: agents commit
  plan files to `main` at the same time.
* Stop an agent before checking its worktree; kill by PID only.
* No test starts a real external program (opener, editor).
* cargo-mutants: `-j 2`, `CARGO_PROFILE_DEV_DEBUG=0`, one crate a run;
  `--features tree-sitter` only for codeless and codeless-core; a
  library's mutants also run with `--test-package codeless` when the
  binary's tests cover it.
* No stress, soak or mutants runs overnight.

## Where to find more

* Plan and progress: `plan/README.md`, the track READMEs,
  `python3 plan/status.py`; a milestone's adjustments, re-checks,
  mutants and demos are in its `notes.md`.
* Decisions: `docs/decisions.md` (D1–D9, P1–P85; the next is P86).
* What happened, and why: `plan/journal.md`.
* Working method: `docs/execution-guide.md`; rules: `CLAUDE.md`.
