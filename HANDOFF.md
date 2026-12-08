# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-07, evening (21:30).

## Now

* Merged on 2026-12-07 (journal): fifteen stories. `verify-main` and
  `stress-main` are worktrees for checks. `main` was pushed at
  00aeb723; later merges are not pushed.
* **call-hierarchy** (code 3) merged at 21:50 (ci, red 4 of 4, stress
  10 of 10).
* **status-refresh** (git 2) in `../codeless-wt/status-refresh`:
  implemented (red 1 of 1 and ci in the agent's run, 21:49); the
  orchestrator's verification (merge `main`, ci, both clippy, red)
  and the merge are left for the next session.
* **agent-recipe** (ext 3) in `../codeless-wt/agent-recipe`: verified
  (ci, red 1 of 1); waits only for Andreas's check (below). Its
  `target/` was deleted; merge `main` in and rerun ci before merging.

## Next (no answer from Andreas needed)

1. **staleness** (code 3's last story; it builds on call-hierarchy's
   `Provider::later_counted`).
2. git 2 in its order (notes, "Re-checked 2026-12-07"):
   verify and merge **status-refresh**, then diff-document (contract edits first:
   `git.diff`, `git.show`, `DocumentKind::Diff`), then diff-look
   beside hunk-navigation, then gutter-marks.
3. Milestone ends when every story is merged: ext 3 (after
   agent-recipe), code 3 (after staleness): mutants, demo, tick.

## Waiting on Andreas

* **Milestone ticks after the demos**: git 1, tui 12 and ext 4 have
  every story merged and a clean mutants proof.
  `untracked/demos-2026-12-06.md` (directory pane, `W`, blame, a
  large paste, the backtick key) and `untracked/demos-2026-12-07.md`
  (1–2: sending to zellij and tmux, follow mode).
* **Checks on his setup**, step by step in `demos-2026-12-07.md`:
  section 3, kitty (send-adapters-kitty-wezterm is merged, his check
  goes into its As built); section 4, zellij and Claude Code (blocks
  agent-recipe's merge). The zellij version on his remote host.
* **SSH key**: GitLab says his key expires soon; make a new one.
* **Decision to confirm**: a selection with a tag character copies
  as U+FFFD and is not refused; only link targets and file names are
  (yank-tag-characters).
* **Open question**: should entries the ignore rules match look dim in
  the directory pane, like dotfiles? Not filed.
* **Windows checks** (a VM): windows-opener and
  windows-open-executables (release 2).
* **The project's name**: shortlist pathlamp, linewalk,
  filelantern/textlantern; ghostwalk leaned to on 2026-11-14. Blocks
  the rename, publishing, release builds and packages.
* **Release builds' 11 questions**; **how macOS and Windows are
  tested** (term 5); **accounts** (crates.io on the private GitHub
  account, the AUR, a Homebrew tap); **small choices**: bookmark keys
  (P87), the finder's several matches.

## Known, not yet a story

* `crates/codeless/tests/serve.rs`
  `sigterm_ends_the_server_whose_socket_file_was_replaced_and_leaves_the_replacement`
  failed once in a stress run (2026-12-07, exit 1 for 0, three builds
  running), then passed 20 of 20 pinned to one CPU. A second failure
  makes it a release 2 bug story.
* macOS, unconfirmed: notify's kqueue may miss an in-place write to an
  open file (ext 4's re-check, from reading notify 8.2.1's source).

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* Disk, not a count, limits worktrees: check `df -h /` before each new
  one and keep at least 60 GB free; a busy worktree's `target/` grows
  to 60-80 GB (2026-12-06), so budget 80 GB each. Remove a worktree as
  soon as it is merged; an idle worktree's `target/` is a cache that
  may be deleted, and `target/debug/incremental` may be deleted where
  no `rustc` runs. One heavy check at a time per worktree, never two
  stress or mutants runs at once, never a shared `CARGO_TARGET_DIR`.
  A timing-sensitive test that fails under load is rerun once before
  it is treated as a bug, and then gets a release 2 bug story.
* `cargo xtask ci`, `red` and `stress` run the tests in a hostile home
  and remove it after; a binary test starts codeless through
  `crates/codeless/tests/common` (`codeless()`), never a bare `Command`.
* inotify watches held elsewhere (a codegraph daemon) can time
  file-watch tests out.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`. Shipped commands are listed in several tests:
  `crates/codeless/tests/run.rs`, `codeless-core/tests/commands.rs`,
  `discover.rs`, both `user_commands.rs` and `xtask/tests/docs.rs`; a
  new command adds its name there, and a split-roles brief says who
  does. Commit with explicit paths, never `git commit -a`.
* An agent whose permission check refuses an edit stops and reports;
  the orchestrator never makes that edit in its place, it asks
  Andreas. Edits to existing tests beyond a brief also go to him.
* Stop an agent before checking its worktree; kill by PID only.
* cargo-mutants: `-j 2`, `CARGO_PROFILE_DEV_DEBUG=0`, one crate a run,
  `--test-package codeless` where the binary's tests cover a library.
  A milestone's code is the lines still at HEAD (`git blame`) that came
  from its story branches' own commits, given as `--in-diff`.
  codeless-core skips `fs_root.rs`'s working-directory test (the copy
  has no `.git`). Each run takes `flock
  /tmp/claude-1000/codeless-mutants.lock` and waits while `pgrep -f
  '[t]arget/debug/xtask stress'` finds one; agents keep scripts in
  folders of their own. No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P90). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
