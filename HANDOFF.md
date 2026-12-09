# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-09, evening.

## Now

* Merged 2026-12-09 (journal): test-temp-dirs (five stories),
  ptytest-replacement-char, ext 3 session-names, release 2
  option-did-you-mean and wrap-too-wide-says-why. `main` not pushed
  since dc14356e.
* **Waiting for the orchestrator's checks, in worktrees:**
  `keys-feed-sequence` (red 2 of 2, stress 10 of 10; the last ci failed
  only in its property test, racing a finder's project walk: fixed in
  35c4b079 by waiting for idle jobs; one unexplained failure, `emacs
  f1 alt-> alt-, N`, is a regression seed: watch it. Then one ci,
  merge, delete its 156 GB `target/`). `record-row-step` (six review findings fixed; ci, clippy
  without default features and red still to run; strike its last
  criterion: `view.scroll`'s `line` was right).
* **git 2 mutants** (scripts and results kept outside git, beside the
  demo files): codeless-git 0 missed but 71 timeouts (read why first),
  codeless-tui 19 missed of 99; codeless-core stopped (disk full),
  rerun alone in daytime. Then the report, Andreas's demo (section 8
  of the demo file of 2026-12-08), the tick.
* **code 3** waits for Andreas's demo (sections 1-2 of 2026-12-08).

## Next (no answer from Andreas needed)

1. Merge keys-feed-sequence and record-row-step (above).
2. git 2 mutants: codeless-core, then the report.
3. release 2, from Andreas's report of 2026-12-09: record-selection (5,
   opus, split roles; after record-row-step; its contract rows
   `view.column`, `sel.start`, `view.record` written first);
   keys-feed-nested (3, opus); panic-hook-socket (2, opus).
4. ext 3 in order: session-title (3, split roles), send-panes-zellij
   (5, split roles), send-panes-tmux (3, split roles); contract rows
   in ext 3's notes, written before each dispatch.

**Disk:** a worktree running ci, red and long property tests reaches
100-150 GB; the disk filled twice on 2026-12-09 (other projects build
too). At most two story worktrees at once; agents never run `cargo
xtask red`.

## Waiting on Andreas

* **Demos** (files of 2026-12-06, -07, -08, outside git): 2026-12-08
  (code 3, staleness, git 2); 2026-12-07 sections 2-3; 2026-12-06
  (directory pane, `W`, blame, a paste, backtick). The ticks
  of git 1, tui 12, ext 4, code 3 and git 2 wait for them. Demos as he
  asked: literal ordered steps, what happens and why, fenced code.
* **Open question**: `--wait` does not wait for the symbol index (a
  first `sym.callers` after `serve` is `complete:false`,
  `waiting_for:["index"]`); as documented, or to change?
* **SSH key** expires soon (GitLab). **Confirm**: a tag character
  copies as U+FFFD. **Open**: ignored entries dim? **Windows** (a VM).
* **From 2026-12-09:** Unicode letters in a session's default name
  (ASCII now: `åäö` gives `codeless`, no look-alikes)? A lock file per
  socket, so a suspended macOS viewer with a full queue keeps its name
  (Linux is fixed; it changes the runtime directory's layout)?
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
* Disk: keep 60 GB free (`df -h /` before each heavy step); an idle
  `target/`, and `target/debug/incremental` where no `rustc` runs, may
  be deleted. One heavy check per worktree, `cargo xtask red` last and
  alone; never two stress or mutants runs, never a shared
  `CARGO_TARGET_DIR`. A test failing under load is rerun once; failing
  again, it gets a release 2 bug story.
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
* cargo-mutants: the run script of 2026-12-09 is kept beside the demo
  files (`--in-diff` of the milestone's lines still at HEAD,
  `--test-package <crate> --test-package codeless`, the mutants
  lock). No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P93). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
