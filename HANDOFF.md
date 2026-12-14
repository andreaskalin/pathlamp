# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-14, 19:40. `main` pushed (05a83b16). In flight: code
6 format-large-job, worktree `../pathlamp-wt/format-large-job`: ci and
red passed; `cargo xtask stress` on CPU 0 since 17:57; merge if 10/10.

## Now

* **`gh` may switch to `andreaskalin-rs`** (his day job, same machine;
  LXC containers planned). Check `gh api user -q .login` is
  `andreaskalin` right before each `gh` call; stop if not.
* **Merged, waiting for GitHub run 49359144239 to tick:** term 5's
  macos-test-assumptions and windows. SSH key fixed; `gh` may switch.
* **code 6: 8 of 11 ticked** (P97). Left: format-large-job (stress),
  then wave 6, format-outline and format-jsonl. Its `format.max_line`
  default is 64 KiB (a formatted line is laid out whole; 15 ms per
  64 KiB in release). Question 14 in its notes is open.
* **Release 2 today:** ticked parallel-test-binaries,
  config-issues-in-line-order, go-to-end-of-long-line,
  send-ui-temp-leftover (leftover never reproduced; reopen if seen),
  long-line-pieces (P98), help-wraps (Andreas: `--help` wraps).
  Open: long-line-layout-cost (the viewer half, 8 pts, opus; after
  long-line-pieces), lock-file-edges (needs stress), the Windows opener
  stories (his Windows test), record-view-scroll (keys his).
* His `pathlamp` runs `main`'s `target/release/pathlamp`: rebuild
  after `cargo clean` or a merge he may try (rebuilt 18:57).

## Next

1. format-large-job: stress result, merge, tick, rebuild release.
2. code 6 wave 6: format-outline and format-jsonl, in parallel; then
   the milestone end (mutants on code 6's changed code, the demo).
3. long-line-layout-cost (viewer half), opus, after code 6.
4. Read run 49359144239; tick the two term 5 stories if they pass.
5. Term 5 macos (after GitHub); ext 3 after code 6.

## Waiting on Andreas

* **Remind him (2026-12-14):** say in the README that pathlamp is made
  with AI, and Claude for the code (his wish; not written yet). Decide
  the copyright holder (himself or Ctrlmeta AB, which he owns
  wholly) before the first publish. The Region Stockholm contract
  (K 2025-8610, section 21) claims only the results of the service:
  checked 2026-12-14, no claim on pathlamp, no exclusivity clause.
* **changes-on-macos:** FSEvents (recommended), kqueue per file, or
  `user.changes` off on macOS.
* **code 6, defaults taken 2026-12-14 (P97, questions 3-13 in its
  notes):** to reverse if he wants; question 14 (an invalid `.xml`
  opens silently, unlike `.json`) open, default: make XML like JSON.
* **Default taken 2026-12-14:** `format.max_line` 64 KiB (P97's
  question 4 allowed lowering it).
* **Defaults taken 2026-12-13:** a worker's panic message is printed
  after the terminal is left (panic-message-sanitised).
* **Default taken:** parallel-test-binaries runs only the 12 budget
  tests alone, not every timing-sensitive package (430 of 620).
* **Publishing 0.1.0** (crate-publish): when he says (P95).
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
