# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-15, evening. `main` is ahead of `origin` since
c31e940a (Andreas pushed at about 11:00); push at a natural stop.

## Now

* **New way of working (Andreas, 2026-12-15, all seven proposals):**
  don't idle between stories; the full suite once per story, by the
  orchestrator, as `cargo xtask ci --affected main..<branch>` (it runs
  everything when needed and says why); agents test only what they
  touch; stress weekly on `main` and for stories that change threads,
  scheduling or timeouts (scoped with `--packages`); an opus review of
  each day's merges. `docs/execution-guide.md` (Verify, Review,
  Pacing). `xtask red` now runs only the touched crates' tests
  (25-90 s instead of 7-30 min).
* **Time measurement, day two (2026-12-16):** measure the day as on
  2026-12-15 (`python3 untracked/timeuse.py` over the transcripts; the
  day's timeline from this session's transcript) and add it to
  `untracked/time-use-2026-12-15.md`; report to Andreas.
* **gh:** Andreas switched to `andreaskalin-rs` at about 11:00 (day
  job). Check `gh api user -q .login` is `andreaskalin` right before
  each `gh` call; stop if not. CI run 49486903909 (macos job for
  macos-tests-second-pass) has not been read.
* **code 6's end:** mutants interrupted at 526 of 608 `pathlamp-data`
  mutants (code 6 notes, "Mutants, 2026-12-15"). Tomorrow, daytime:
  move `../pathlamp-wt/verify-main` to `main`, regenerate the diff
  (`untracked/mutants-2026-12-15-code6/mkdiff.py` over `c6.commits`),
  `--iterate` on `pathlamp-data`, then layout, config, core
  (`tree-sitter`), tui, with `--timeout 300`; a stop file in `run.sh`,
  never SIGSTOP the job. Count orphaned servers after (ticks release 2
  test-server-dies-with-test, criterion 2). Then read survivors, his
  demo (`untracked/demos-2026-12-14.md`), tick code 6.
* **Nothing in flight.** ext 3 session-title and send-panes-zellij
  merged in the evening (the latter: a failing pane list ends a send
  with its call's result, contract adjusted); `main` pushed at
  9dbc2629 after a full suite; the merge after it is not pushed.
  Run 49486903909's macOS job: two fixes confirmed, `file_list` moved
  to term 5 macos; mux-smoke failed once (release 2 notes).

## Next

1. code 6's end (above).
2. ext 3's end: all stories merged; mutants on its changed code
   (after code 6's), then his demo `untracked/demos-2026-12-16.md`
   (tried headless). release 2 send-target-fixes (the second review
   of 2026-12-15): split roles, tests being written.
3. Release 2's rest waits for Andreas (Windows opener stories,
   record-view-scroll keys, changes-on-macos, publishing, release
   builds' questions); term 5 macos and windows-pipe.
4. Weekly stress on `main` (first one due 2026-12-21 at the latest).
5. Push at a natural stop (his push or `gh` as `andreaskalin`).

## Waiting on Andreas

* **ext 3 demo findings (2026-12-16 file):** after `user.send_panes`
  opens its list, the selection is gone (`sel.none` on the next
  send); a sent text has two blank lines before `path:line` (the
  selection's last line feed and the template's). Behaviour: his
  call during the demo. No send key is bound (as send-ui decided).

* **TDD: red commits in a row** (his question, 2026-12-15 evening):
  Fable's second opinion in `untracked/tdd-red-batches-2026-12-15.md`
  (one red, green, refactor at a time in briefs and the guide; enforce
  adjacent reds in `xtask red` except split roles; split roles' tests at
  the public boundary). Nothing changed until he decides. He added
  (2026-12-15): as a general principle the test writer and the
  implementer should be separate agents; propose how that and "one red
  at a time" fit together, for all stories.

* **Defaults taken 2026-12-15, to reverse if he wants:**
  `pathlamp-text` built optimised in debug builds (sideways-reach-cost);
  the long-line budget bound 2 s debug / 400 ms release (for CI
  runners); `viewer-panic-test-race` fixed as a product bug in the
  panic hook (cleanups always run).
* **Remind him (2026-12-14):** say in the README that pathlamp is made
  with AI, and Claude for the code; decide the copyright holder
  (himself or Ctrlmeta AB) before the first publish.
* **changes-on-macos:** FSEvents (recommended), kqueue per file, or
  `user.changes` off on macOS.
* **code 6 question 14** (an invalid `.xml` opens silently): default
  make XML like JSON. Defaults of 2026-12-14 (P97 questions 3-13,
  `format.max_line` 64 KiB) as before.
* **Older defaults and opens** (unchanged): see `plan/journal.md`
  2026-12-12 to 12-14 — record view selection and keys,
  keys-feed-sequence's `sym.*`, `--wait` and the symbol index, pasted
  tab, release builds' 11 questions, accounts, bookmark keys.
* **Publishing 0.1.0** (crate-publish): when he says (P95).

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same; stress pins CPU
  0, so the rest runs on `taskset -c 1-7,10-31` meanwhile.
* At most two story worktrees (each `target/` reaches 100-160 GB);
  `verify-main` is separate. Disk: keep 60 GB free.
* Agents never run `cargo xtask ci`, `red` or `stress`; the
  orchestrator runs `ci --affected` and `red` once per story. A test
  failing under load is rerun once; failing again, it gets a release 2
  bug story.
* Split roles (sanitising, layout's source mapping, the main loop,
  panic cleanup): test writer, `xtask red`, implementer; check
  `git diff <last red>..HEAD` on test code.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`. Explicit paths, never `git commit -a`.
* `TaskStop` an agent after its report; kill by PID only; never
  SIGSTOP a background job's top process.
* No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P100). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
