# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-09.

## Now

* Merged on 2026-12-09 (journal): test-temp-dirs, split into five
  stories (temp-dirs-core, -tui, -binary, -rest, -guard), and the bug
  story ptytest-replacement-char found on the way. A full ci run now
  leaves nothing in its temp directory. `main` was pushed at dc14356e
  (2026-12-09); only this handoff correction is after it.
* Nothing runs; only the idle check worktrees `verify-main` and
  `stress-main`.
* **git 2** has every story merged: its milestone-end mutants run is
  next (a library crate's run names both `--test-package <crate>` and
  `--test-package codeless`: code 3's run of 2026-12-08 named only the
  binary's and its index survivors were mostly false), then Andreas's
  demo (section 8 of the demo file of 2026-12-08 is gutter-marks).
* **code 3**: every story merged, survivors handled; waits for Andreas's
  demo (sections 1 and 2 of the demo file of 2026-12-08), then tick.

## Next (no answer from Andreas needed)

1. git 2 mutants (a long run: daytime only, one at a time, under the
   mutants lock).
2. ext 3 in order: session-names (5, opus; contract rows in ext 3's
   notes, "The pane is chosen per viewer"), session-title (3, split
   roles), send-panes-zellij (5, split roles), send-panes-tmux (3,
   split roles). The orchestrator writes each story's contract rows
   before its dispatch.
3. release 2: keys-feed-sequence (2), option-did-you-mean (2, after
   send-pane: done).

## Waiting on Andreas

* **Demos** (the demo files of 2026-12-06, -07 and -08, kept outside
  git on this machine): 2026-12-08 (code 3 milestone demo, staleness,
  git 2 with gutter-marks); 2026-12-07 sections 2 (follow mode) and 3
  (kitty); 2026-12-06 (directory pane, `W`, blame, a large paste, the
  backtick key). The milestone ticks of git 1, tui 12, ext 4, code 3
  and git 2 wait for them. His report on 2026-12-07's (sections 1 and
  4 done) is beside them. Write demos as he asked: literal ordered
  steps, what happens and why, fenced code blocks.
* **Open question**: `--wait` does not wait for the symbol index (a
  first `sym.callers` after `serve` is `complete:false`,
  `waiting_for:["index"]`); as documented, or to change?
* **SSH key** expires soon (GitLab). **To confirm**: a selection with
  a tag character copies as U+FFFD (yank-tag-characters). **Open**:
  ignored entries dim in the directory pane? **Windows checks** (a VM).
* **The project's name**: shortlist pathlamp, linewalk,
  filelantern/textlantern; ghostwalk leaned to on 2026-11-14. Blocks
  the rename, publishing, release builds and packages.
* **Release builds' 11 questions**; macOS and Windows testing (term
  5); accounts (crates.io, AUR, Homebrew); bookmark keys (P87), the
  finder's several matches.

## Known, not yet a story

* `crates/codeless/tests/serve.rs`
  `sigterm_ends_the_server_whose_socket_file_was_replaced_and_leaves_the_replacement`
  failed once under load (2026-12-07). A second failure: a bug story.
* `crates/codeless-tui/tests/git_marks.rs`
  `after_a_reload_the_old_revision_s_marks_are_never_drawn` failed once
  under two mutants runs (2026-12-08), passed alone. A second failure:
  a bug story.
* macOS, unconfirmed: notify's kqueue may miss an in-place write.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* Disk limits worktrees: keep 60 GB free (`df -h /` before each);
  a busy `target/` is 65-75 GB, at most three heavy jobs at once (54
  GB on 2026-12-08). An idle `target/`, and `target/debug/incremental`
  where no `rustc` runs, may be deleted. One heavy check per worktree,
  `cargo xtask red` last and alone; never two stress or mutants runs,
  never a shared `CARGO_TARGET_DIR`. A test failing under load is
  rerun once; failing again, it gets a release 2 bug story.
* **Temp directories in tests:** a test holds a `tempfile::TempDir`
  (convention and lessons in release 2's notes, "Temp directories in
  tests"); `cargo xtask ci` runs its test step in a private
  `/tmp/xt-XXXXXXXX`, fails on anything left, and its `temp-grep` step
  rejects `temp_dir()` and `/tmp` in test files.
* A binary test starts codeless through `crates/codeless/tests/common`
  (`codeless()`), never a bare `Command`.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`; a new command joins the shipped lists (`run.rs`,
  `commands.rs`, `discover.rs`, both `user_commands.rs`,
  `xtask/tests/docs.rs`). Explicit paths, never `git commit -a`; some
  `proptest-regressions` folders are tracked.
* An agent whose permission check refuses an edit stops and reports;
  the orchestrator asks Andreas, never edits in its place.
* Stop an agent before checking its worktree (`TaskStop`) and check
  with `ps` that nothing of its runs; kill by PID only, never `pkill -f`.
* cargo-mutants: `-j 2`, `CARGO_PROFILE_DEV_DEBUG=0`, one crate a run,
  `--test-package <crate> --test-package codeless` for a library crate.
  A milestone's code is the lines still at HEAD (`git blame`) that came
  from its story branches' own commits, given as `--in-diff` (the
  scripts of 2026-12-08's code 3 run are kept beside the demo files).
  codeless-core: `--features tree-sitter`, skip `fs_root.rs`'s
  working-directory test. Each run takes `flock
  /tmp/claude-1000/codeless-mutants.lock` and waits while `pgrep -f
  '[t]arget/debug/xtask stress'` finds one. No stress, soak or mutants
  runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P93). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
