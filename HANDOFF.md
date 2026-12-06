# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-06, evening (the machine shut down between 20 and 21).

## Now

* Nothing runs. Twenty stories were merged on 2026-12-06 (journal).
* Three story branches are open, each in its worktree under
  `../codeless-wt/`:
  * **change-feed** (ext 4, split roles): implemented; red 3 of 3 and
    the full ci passed on the orchestrator's run. Stress was running
    at shutdown: run `cargo xtask stress` in its worktree, then merge
    and tick. (If this line is stale, `git log main` says.)
  * **later-answers** (code 3): implemented; the agent's ci passed,
    the orchestrator's red and ci were running at shutdown. Still
    needed: those results, then `cargo xtask stress` (the story asks
    for it), then merge. Criterion 6 moved to codegraph-provider;
    its contract row is on `main`.
  * **send-adapters** (ext 3, split roles): the red step only (4 red
    commits, checked by the agent, not yet by the orchestrator: run
    `cargo xtask red main..send-adapters` first). The contract rows
    are on `main` (0dab6dc9). Next: the implementing agent (sonnet),
    whose brief must say it may not change the red tests; the stubs
    in `codeless-ext/src/send.rs` and `codeless-core/src/commands/
    send.rs` are its to fill; it adds `codeless-text` to
    `codeless-ext` and the `[send]` reserved table in
    `codeless-config`.
* `main` is ahead of `origin/main` (GitLab) by about 240 commits.
  Only Andreas pushes (`ssh-add` first, or `SSH_AUTH_SOCK= git push`).
* The worktrees `stress-main` and `verify-main` are for checks.

## Next (no answer from Andreas needed)

1. Finish the three branches above, in that order.
2. Milestone ends, now that every story of each is merged: **tui 12**
   and **git 1**: `cargo-mutants` on each milestone's changed crates
   (rules below), results in the milestone's `notes.md`, then the
   demo for Andreas, then tick the milestone. Daytime only.
3. ext 4 follow-mode (after change-feed); release 2
   followed-unindexed-message (1 pt, after later-answers); code 3
   tags-provider, codegraph-provider, call-hierarchy, staleness;
   ext 3 send-ui, send-adapters-kitty-wezterm, agent-recipe.
4. git 2 (review) has had no adjustment against the code yet: that
   comes before its first dispatch.

## Waiting on Andreas

* **The demos of 2026-12-06**: `untracked/demos-2026-12-06.md` (the
  quiet-tree directory pane, `W` wrapping it, blame, a large paste,
  the backtick key). The demos of 2026-12-05 are still open too.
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
  Enter, kitty remote control, `zellij action paste` (send-adapters'
  test agent saw tmux 3.7c and zellij 0.45.1 bracket a paste).
* **Small choices**: bookmark keys (need a prompt for the name, P87);
  the file finder offering several matches (backlog). **Push** `main`.

## Known, not yet a story

* macOS, unconfirmed: notify's kqueue may miss an in-place write to an
  open file (ext 4's re-check, from reading notify 8.2.1's source).
* git.blame reads the file before git runs; the runner's `start_with`
  can fail the build (blame-view's As built). Tabs in a blame line
  expand from the gutter's end (known limit, story's note).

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
* A failing `xtask red` keeps its output in
  `target/xtask-red-evidence/<sha>/`. inotify watches held elsewhere
  (a codegraph daemon runs here) time file-watch tests out.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`. Shipped commands are listed in several tests:
  `crates/codeless/tests/run.rs`, `codeless-core/tests/commands.rs`,
  `discover.rs`, both `user_commands.rs` and `xtask/tests/docs.rs`; a
  new command adds its name there, and a split-roles brief says who
  does. Commit with explicit paths, never `git commit -a`.
* An agent whose permission check refuses an edit stops and reports;
  the orchestrator never makes that edit in its place, it asks
  Andreas. Edits to existing tests beyond a brief also go to him.
* Stop an agent before checking its worktree; kill by PID only. No
  test starts a real external program (opener, editor).
* cargo-mutants: `-j 2`, `CARGO_PROFILE_DEV_DEBUG=0`, one crate a run,
  `--test-package codeless` where the binary's tests cover a library.
  No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P90). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
