# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-12, evening.

## First thing on 2026-12-13: the rename and the move to GitHub

* **Decided (P93 in `docs/decisions.md`):** the repository and CI move
  to GitHub, Andreas's private account `andreaskalin`, no GitLab
  mirror, together with the rename, so URLs change once. Never
  `andreaskalin-rs` (only for `~/win/git`): run `gh auth status`
  before any `gh` command.
* **Andreas answers in the morning:** the name, pathlamp or ghostwalk
  (he feels ghostwalk is better; "kill your darlings"). Then ask
  whether the environment variables and the config directory take the
  full name or a short prefix.
* **He creates** the GitHub repository; nothing is pushed there before.
* **The rename touches:** 23 `codeless-*` crates, `CODELESS_*` env vars,
  `~/.config/codeless`, the cache and runtime directories, the socket
  path, xtask's CI volume names, README and CLAUDE.md (the tagline is
  a pun on `less`), docs, the local folder and the worktree folder.
  The move: `.gitlab-ci.yml` becomes a workflow (Linux, macOS, Windows,
  arm64), release-pipeline and crate-publish follow. Plan it as
  stories first; no branch is open now.
* `main` is local only since ff23e222 (pushed to GitLab 2026-12-11).

## Now

* Merged 2026-12-12 (journal), eleven stories, nothing in flight, no
  worktree.
* **socket-lock-file** is merged but not ticked: AC1's macOS half is
  proved only by CI's macOS job (after the move).

## Next (no answer from Andreas needed)

1. The rename and the move, once he has answered (above).
2. release 2: implicit-links-relayout-cost (5, opus, split roles;
   measured, route chosen in its file), record-cursor-empty-row (2;
   its default needs a sentence in the `view.column` contract row
   first).
3. ext 3 in order: session-title (3, split roles), send-panes-zellij
   (5, split roles), send-panes-tmux (3, split roles); contract rows
   in ext 3's notes, written before each dispatch.

**Disk and CPUs:** a worktree running ci, red and long property tests
reaches 100-160 GB. At most two story worktrees at once; agents never
run `cargo xtask red`. `cargo xtask stress` pins itself to CPU 0 and
takes about 2.5 hours: while it runs, run everything else with
`taskset -c 1-7,10-31`. `TaskStop` an agent after its report.

## Waiting on Andreas

* **The name** and the GitHub repository (above).
* **Defaults taken 2026-12-12, to reverse if he wants:** a selection
  in the record view is values only, one per line (labels would need
  multi-range selections); `j` after a drag in the record steps a row;
  the budget of one key in `/` is 50 ms release, 400 ms debug
  (`crates/codeless-tui/tests/search_keystroke_budget.rs`); a record
  with no values refuses the column cursor (record-cursor-empty-row);
  record-view-scroll's keys go to him in its plan.
* **Demos:** `untracked/demos-2026-12-11.md` (code 3, git 2 and four
  release 2 stories; code 3 and git 2 wait only for theirs) and 5c of
  2026-12-10 (kitty send, `user.send_pane`).
* **Confirm** paste-into-prompt: a pasted tab is removed, not a space.
* **Open:** keys-feed-sequence's property no longer feeds `sym.*`
  keys (they race the index); get that back, or leave it?
* **Open:** `--wait` does not wait for the symbol index (a first
  `sym.callers` after `serve` is `complete:false`); as documented, or
  change?
* **Confirm:** tag character copies as U+FFFD. Ignored dim? Windows VM.
* **Release builds' 11 questions**; macOS and Windows testing (term
  5, now by GitHub runners); accounts (crates.io, AUR, Homebrew);
  bookmark keys (P87), the finder's several matches.

## Known, not yet a story

* The paste budget tests (`crates/codeless-tui/tests/paste_search_budget.rs`,
  1.5 s) went over in 21 of 120 runs with 24 test binaries at once
  (2026-12-12); never under `xtask ci` or stress. A real failure: a
  bug story.
* A far jump in a document of giant paragraphs takes 1.8 s debug,
  275 ms release (release 2 notes, 2026-12-12); a story if it still
  shows after implicit-links-relayout-cost.
* `crates/codeless/tests/serve.rs`
  `sigterm_ends_the_server_whose_socket_file_was_replaced_and_leaves_the_replacement`
  and `crates/codeless-tui/tests/git_marks.rs`
  `after_a_reload_the_old_revision_s_marks_are_never_drawn` each failed
  once under load; a second failure: a bug story.
* macOS, unconfirmed: notify's kqueue may miss an in-place write.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* Disk: keep 60 GB free (`df -h /` before each heavy step). One heavy
  check per worktree, `cargo xtask red` last; never two stress or
  mutants runs, never a shared `CARGO_TARGET_DIR`. A test failing
  under load is rerun once; failing again, it gets a release 2 bug
  story. `cargo xtask red` runs debug builds: a budget test must be
  red there too.
* Agents write logs inside their worktree's `target/`, never fixed
  names in a shared scratch directory (two clobbered each other).
* A wait loop must not match itself: `pgrep -f "^target/debug/xtask"`.
* Temp directories in tests: a test holds a `tempfile::TempDir`;
  `cargo xtask ci` fails on anything left and rejects `/tmp` in tests.
* A binary test starts codeless through `crates/codeless/tests/common`.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`; a new command joins the shipped lists (`run.rs`,
  `commands.rs`, `discover.rs`, both `user_commands.rs`,
  `xtask/tests/docs.rs`). Explicit paths, never `git commit -a`.
* An agent whose permission check refuses an edit stops and reports.
* Stop an agent before checking its worktree; kill by PID only.
* No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P94). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
