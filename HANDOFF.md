# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-13.

## Now

* **Renamed to pathlamp** (P94) and **on GitHub** (P93): `origin` is
  `git@github-private:andreaskalin/pathlamp.git` (GitLab kept as
  `gitlab`). CI runs daily, on demand (`gh workflow run ci -R
  andreaskalin/pathlamp`) and on tags, not per push (P96); push at
  natural stopping points; never a `v*` tag without Andreas.
* **GitHub state:** every Linux job passes (one arm64 flake noted).
  macOS and Windows run `continue-on-error`, the comment naming the
  story that blocks them: changes-on-macos (⚠️ his choice) and, if the
  evening run (49141697471) shows the test step working, the next
  Windows failure; else windows-xtask-exe-lock is not done.
* **To tick tomorrow:** windows-xtask-exe-lock (when the `windows` job
  runs its tests), parallel-test-binaries (run `cargo xtask stress` on
  `main`, 10 of 10, in the daytime: about 2.5 hours on CPU 0).
* Worktree `../pathlamp-wt/tests-write-user-state` is merged but kept:
  its `target/leak` was a refused delete; removing it waits for him.
  The main checkout's `target/` (76 GB) predates build-disk-size.
* **He moves the project folder himself on the evening of 2026-12-13**:
  then Claude's memory directory moves to the new path key, and any
  worktree needs `git worktree repair` in the moved checkout.

## Next

1. The evening run's results; tick or file stories (one story per next
   failure, named in the job's `continue-on-error` comment).
2. Stress for parallel-test-binaries (daytime).
3. release 2: changes-on-macos (after his choice), panic-message-
   sanitised (3, split roles), lock-file-edges (3, stress), the two
   Windows opener stories (P83, P85), record-view-scroll (keys his).
4. ext 3 in order: session-title, send-panes-zellij, send-panes-tmux
   (split roles; contract rows in ext 3's notes first).

## Waiting on Andreas

* **changes-on-macos:** FSEvents (recommended), kqueue per file, or
  `user.changes` off on macOS.
* Clear the test-written index files in `~/.cache/pathlamp/index`?
* Remove the tests-write-user-state worktree with its `target/leak`?
* **Default taken:** parallel-test-binaries runs only the 12 budget
  tests alone, not every timing-sensitive package (430 of 620).
* **Publishing 0.1.0** (crate-publish): when he says (P95).
* **Default taken 2026-12-13:** `ci-container` reads the GitHub
  workflow file (github-move).
* **Defaults taken 2026-12-12, to reverse if he wants:** a selection
  in the record view is values only, one per line (labels would need
  multi-range selections); `j` after a drag in the record steps a row;
  the budget of one key in `/` is 50 ms release, 400 ms debug
  (`crates/pathlamp-tui/tests/search_keystroke_budget.rs`); a record
  with no values refuses the column cursor (error 1002, kind
  `view.no_value`; built, record-cursor-empty-row);
  record-view-scroll's keys go to him in its plan.
* **Demos:** `untracked/demos-2026-12-12.md` (today's: the record
  view, keys.feed, speed, split paste, lock file; the drag not tried
  headless), `untracked/demos-2026-12-11.md` (code 3 and git 2 wait
  only for theirs), 5c of 2026-12-10 (kitty send).
* **Open:** keys-feed-sequence's property no longer feeds `sym.*`
  keys (they race the index); get that back, or leave it?
* **Open:** `--wait` does not wait for the symbol index (a first
  `sym.callers` after `serve` is `complete:false`); as documented, or
  change?
* **Confirm:** a pasted tab is removed, not a space (paste-into-prompt);
  tag character copies as U+FFFD. Ignored dim? Windows VM.
* **Release builds' 11 questions**; macOS and Windows testing (term
  5, now by GitHub runners); accounts (crates.io, AUR, Homebrew);
  bookmark keys (P87), the finder's several matches.

## Known, not yet a story

* Four, in release 2's notes ("Known, not yet a story"): a second
  failure of any of them is a bug story.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* At most two story worktrees (each `target/` reaches 100-160 GB);
  agents never run `cargo xtask red`; stress pins CPU 0 for about
  2.5 hours, so the rest runs on `taskset -c 1-7,10-31` meanwhile.
* Disk: keep 60 GB free (`df -h /` before each heavy step). One heavy
  check per worktree, `cargo xtask red` last; never two stress or
  mutants runs, never a shared `CARGO_TARGET_DIR`. A test failing
  under load is rerun once; failing again, it gets a release 2 bug
  story. `cargo xtask red` runs debug builds: a budget test must be
  red there too.
* Agents log inside their worktree's `target/`, never fixed names in a
  shared directory; a wait loop uses `pgrep -f "^target/xtask/debug/xtask"`.
* Tests hold a `tempfile::TempDir` (ci rejects `/tmp`, leftovers); a
  binary test starts pathlamp through `crates/pathlamp/tests/common`.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`; a new command joins the shipped lists (`run.rs`,
  `commands.rs`, `discover.rs`, both `user_commands.rs`,
  `xtask/tests/docs.rs`). Explicit paths, never `git commit -a`.
* An agent refused an edit stops and reports. `TaskStop` an agent
  after its report; kill by PID only.
* No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P97). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
