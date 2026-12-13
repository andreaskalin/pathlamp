# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-13, 21:10. Nothing in flight; no worktree; `main` pushed.

## Now

* **Renamed to pathlamp** (P94) and **on GitHub** (P93): `origin` is
  `git@github-private:andreaskalin/pathlamp.git` (GitLab kept as
  `gitlab`). CI runs daily, on demand (`gh workflow run ci -R
  andreaskalin/pathlamp`) and on tags, not per push (P96); push at
  natural stopping points; never a `v*` tag without Andreas.
* **GitHub state:** Linux passed except `linux-no-tree-sitter`, broken
  by parallel-test-binaries' race and fixed by runner-cargo-race
  (merged 19:45, verified here with and without default features; not
  yet run on GitHub: the next daily run shows it). macOS (32 failing executables, mostly the kqueue
  watcher) and Windows (109) run `continue-on-error`: plan them as term
  5's work (`plan/term/milestone-5-tiers-platforms.md`), not one story
  per run; the job comments name changes-on-macos and the Windows story
  to be written.
* **To tick tomorrow:** parallel-test-binaries (after runner-cargo-race:
  `cargo xtask stress` on `main`, 10 of 10, daytime, ~2.5 h on CPU 0).
* **Folder moved** to `~/devel/pathlamp` (2026-12-13, evening);
  Claude's memory and session history moved with it.
* **macOS and Windows failures planned** (run 49141697471): sorted by
  cause in term 5's notes (`plan/term/milestone-5-tiers-platforms/notes.md`).
  macOS: release 2's changes-on-macos (the watcher, his choice),
  term 5's new macos-test-assumptions (3 pts: `/private/var`,
  `setsid`, `/bin/true`, BSD `man`, socket path length) and macos
  (`pbcopy`, PTY harness). Windows: no new story; term 5's windows
  switches the job to build + `cargo xtask smoke` (question 11).
  windows-xtask-exe-lock ticked.

## Next

1. Term 5 platform work: macos-test-assumptions first (no decision
   needed), then windows (job to build + smoke), then macos;
   adjust each against the code before dispatch.
2. Stress for parallel-test-binaries (daytime).
3. code 6 (formatted data): adjust its stories against the code,
   contract rows for `view.format`, then dispatch; release 2:
   send-ui-temp-leftover (2, its second failure on 2026-12-13);
   changes-on-macos (after his choice), lock-file-edges (3, stress), the two
   Windows opener stories (P83, P85), record-view-scroll (keys his).
4. ext 3 in order: session-title, send-panes-zellij, send-panes-tmux
   (split roles; contract rows in ext 3's notes first).

## Waiting on Andreas

* **changes-on-macos:** FSEvents (recommended), kqueue per file, or
  `user.changes` off on macOS.
* **code 6:** the key for `view.format`.
* **Defaults taken 2026-12-13:** a worker's panic message is printed
  after the terminal is left (panic-message-sanitised).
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

## How to verify on this machine

* Flaky tests seen once are in release 2's notes ("Known, not yet a
  story"); a second failure makes a bug story.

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
