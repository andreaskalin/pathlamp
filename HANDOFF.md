# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-05, evening.

## Now

* Nothing runs. Every story started on 2026-12-05 is merged and
  verified; the full ci on `main` passes. No story branch is open.
* `main` is ahead of `origin/main` (GitLab) by the day's commits. Only
  Andreas pushes (`ssh-add` first, or `SSH_AUTH_SOCK= git push`).
* Demos of the day's seven merges are prepared for Andreas (outside
  git, named after the date); his answers may become bug stories.
* The worktrees `stress-main` and `verify-main` are for checks.

## Next (no answer from Andreas needed)

In order; check `df -h /` before each worktree (the disk rule below).

1. release 2 bugs found today: tree-watch-window-flaky (before ext 4
   tree-watch-overflow, same file), follow-recipe-broken-pipe,
   reload-watch-rapid-flaky, hostile-home-finish-flaky,
   yank-tag-characters (split roles), keys-doc-backtick.
2. release 2 from the refactoring review: key-turn-settle and
   table-ambiguous-width (split roles), paste-scan-linear,
   platform-which, small-duplicates-2.
3. tui 12 pane looks, in the milestone's order: middle-cut beside
   dir-entry-roles (contract first: the document model's entry role),
   then dir-classes (contract: the class list), dir-tree-look,
   dir-wrap (contract: the `view.wrap` row; split roles),
   dir-path-in-status.
4. Phase 5, ready since P86: git 1 blame-view (reuses commit-show's
   runner `commands/git.rs`), code 3 later-answers, ext 3 send-adapters
   (split), ext 4 tree-watch-overflow then change-feed. Each
   milestone's `notes.md`, "Re-checked 2026-11-15", has the order.

## Waiting on Andreas

* **The demos of 2026-12-05** (prepared outside git).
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
* **Small choices**: bookmark keys (need a prompt for the name, P87);
  the file finder offering several matches (backlog). **Push** `main`.

## Known, not yet a story

* macOS, unconfirmed: notify's kqueue may miss an in-place write to an
  open file (ext 4's re-check, from reading notify 8.2.1's source).

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* Disk, not a count, limits worktrees (Andreas, 2026-12-05): check
  `df -h /` before each new one and keep at least 60 GB free (a
  worktree's `target/` grows to 40–70 GB); remove a worktree as soon
  as it is merged; an idle worktree's `target/` is a cache that may be
  deleted. One heavy check at a time per worktree (red and ci in one
  worktree at once break each other), never two stress or mutants runs
  at once, never a shared `CARGO_TARGET_DIR`. A timing-sensitive test
  that fails under load is rerun once before it is treated as a bug,
  and then gets a release 2 bug story.
* `cargo xtask ci`, `red` and `stress` run the tests in a hostile home
  and remove it after; a binary test starts codeless through
  `crates/codeless/tests/common` (`codeless()`), never a bare `Command`.
* A failing `xtask red` keeps its output and proptest cases in
  `target/xtask-red-evidence/<sha>/`. inotify watches held elsewhere
  (a codegraph daemon runs here) time file-watch tests out.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`. Three tests list every command name
  (`crates/codeless/tests/run.rs`, `codeless-core/tests/commands.rs`,
  `discover.rs`): a new command adds its name there, and a split-roles
  brief says who does. Commit with explicit paths, never `git commit
  -a`: agents commit plan files to `main` too.
* An agent whose permission check refuses an edit stops and reports;
  the orchestrator never makes that edit in its place, it asks Andreas.
* Stop an agent before checking its worktree; kill by PID only. No
  test starts a real external program (opener, editor).
* cargo-mutants: `-j 2`, `CARGO_PROFILE_DEV_DEBUG=0`, one crate a run,
  `--test-package codeless` where the binary's tests cover a library.
  No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P90). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
