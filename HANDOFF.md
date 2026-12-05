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
  `36a4c19e` (pushed 2026-11-15). Only Andreas pushes (`ssh-add` first, or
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

Answered 2026-11-15 (P86), so ready to dispatch:
release 2 search-reading-place, then project-prompt-presets (both
from Andreas's search habits, 2026-11-15); git 1 commit-show (split), then blame-view; code 3 later-answers
beside tags-provider; ext 3 send-adapters (split); ext 4 tree-watcher.
Each milestone's `notes.md`, "Re-checked 2026-11-15", has the order,
the file sets, the split roles and the contract rows to write first.

## Waiting on Andreas

The re-check questions of code 3, git 1, ext 3 and ext 4, tree
search's limit and the hidden tag characters were answered on
2026-11-15 (P86). Still open:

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
* **ext 3 checks on his setup**: Claude Code's paste and trailing
  Enter, kitty remote control, `zellij action paste`.
* **Small choices**: vi/emacs keys for marks and bookmarks; the file
  finder offering several matches (backlog). **Push** `main`.

## Known, not yet a story

* Tag characters: the JSON writer (`wire.rs` `encode`) and
  codeless-tui's own unsafe-character lists (`yank.rs`, `status.rs`,
  `external.rs`) do not treat them as `sanitise` now does
  (hidden-tag-characters' "As built").
* macOS, unconfirmed: notify's kqueue may miss an in-place write to an
  open file (ext 4's re-check, from reading notify 8.2.1's source).

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* Disk, not a count, limits worktrees (Andreas, 2026-12-05): check
  `df -h /` before each new one and keep at least 60 GB free (a
  worktree's `target/` grows to 40–70 GB); remove a worktree as soon
  as it is merged. One heavy check at a time per worktree, never two
  stress or mutants runs at once, never a shared `CARGO_TARGET_DIR`.
  A timing-sensitive test that fails under load is rerun once before
  it is treated as a bug.
* `cargo xtask ci`, `red` and `stress` run the tests in a hostile home
  and remove it after; a binary test starts codeless through
  `crates/codeless/tests/common` (`codeless()`), never a bare `Command`.
* A failing `xtask red` keeps its output and proptest cases in
  `target/xtask-red-evidence/<sha>/`. inotify watches held elsewhere
  (a codegraph daemon runs here) time file-watch tests out.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`. Commit with explicit paths, never `git commit
  -a`: agents commit plan files to `main` too.
* Stop an agent before checking its worktree; kill by PID only. No
  test starts a real external program (opener, editor).
* cargo-mutants: `-j 2`, `CARGO_PROFILE_DEV_DEBUG=0`, one crate a run,
  `--test-package codeless` where the binary's tests cover a library.
  No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P87). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
