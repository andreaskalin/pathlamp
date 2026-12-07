# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-07, afternoon.

## Now

* Merged on 2026-12-07 (journal): ext 3 send-adapters, ext 4
  follow-mode, git-1-mutants, tui-12-mutants, serde-json-advisories.
  `verify-main` and `stress-main` are worktrees for checks.
* Running: **ext-4-mutants** (sonnet, tests only) in
  `../codeless-wt/ext-4-mutants`: the 22 survivors of ext 4's
  milestone-end run (notes, "Mutants, 2026-12-07"). The orchestrator
  verifies it (ci; stress, since it adds watcher and timing tests) and
  merges it.
* `main` is ahead of `origin/main` (GitLab) by about 270 commits.
  Only Andreas pushes (`ssh-add` first, or `SSH_AUTH_SOCK= git push`).

## Next (no answer from Andreas needed)

1. Finish ext-4-mutants.
2. Milestone ticks, once Andreas has seen the demos: **git 1** and
   **tui 12** have every story merged and a clean mutants proof;
   **ext 4** after ext-4-mutants.
3. release 2 followed-unindexed-message (1 pt); code 3 tags-provider,
   codegraph-provider, call-hierarchy, staleness; ext 3 send-ui,
   send-adapters-kitty-wezterm, agent-recipe.
4. git 2 (review) needs its adjustment against the code first.

## Waiting on Andreas

* **The demos**: `untracked/demos-2026-12-07.md` (sending to zellij
  and tmux; follow mode, tried headless; the viewer's redraw, real
  keys and mouse, and his agent pane need his eyes);
  `untracked/demos-2026-12-06.md` (the quiet-tree directory pane, `W`,
  blame, a large paste, the backtick key), which closes git 1 and
  tui 12; the demos of 2026-12-05.
* **Decision to confirm**: a selection with a tag character copies
  as U+FFFD (what is shown) and is not refused; only link targets and
  file names are refused (yank-tag-characters). Say if selections
  should be refused too.
* **Open question**: should entries the ignore rules match look dim in
  the directory pane, like dotfiles? Today only dotfiles are `hidden`
  (the listing cannot know ignored entries). Not filed.
* **Windows checks** (a VM, `cargo build --release` after VS Build
  Tools and rustup): `user.open_with path=a&calc.txt` opens the file,
  no calculator (windows-opener); `path=build.js` refused with 1003,
  opened with an `[open_with.js]` rule (windows-open-executables).
* **The project's name**: shortlist pathlamp, linewalk,
  filelantern/textlantern; Andreas leaned to ghostwalk on 2026-11-14.
  Blocks the rename, publishing, release builds and packages.
* **Release builds' 11 questions**:
  `plan/release/milestone-2-packaging/release-builds.md`.
* **How macOS and Windows are tested** (P71 (1), D3): term 5.
* **Accounts**: crates.io (the private GitHub account, never
  `andreaskalin-rs`), the AUR, a Homebrew tap.
* **ext 3 checks on his setup**: Claude Code's paste and trailing
  Enter, kitty remote control; the zellij version on his remote host
  (send-adapters was checked on zellij 0.45.1).
* **Small choices**: bookmark keys (P87); the finder's several
  matches (backlog). **Push** `main`.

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
