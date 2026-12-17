# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-17, about 11:45. `main` is 712a739d, pushed. The full
suite passed on it locally (676 of 676). CI run 50023628626 on
4fc96070 was the first fully green run (macOS included); since then
only the macOS job's `continue-on-error` was removed and the
`Cargo.toml` #839 comment updated: the next run is the first where a
macOS failure fails the run.

## Now

* **Phase 5 (0.3): every story done.** Code 3, code 6, ext 3 and git 2
  wait only for Andreas's demos (below).
* **Phase 4 (0.2) open:** release 2 has eight stories open, release 3
  one, term 5 one.
  * Waiting for CI runs (no work):
    * term 5 **macos-format-budget**: 4 of 5 green runs on both
      `macos` and `linux-arm64`.
    * release 2 **implicit-links-budget-on-runners**: 2 of 5 runs
      recorded (the layout turns now take 43-139 ms in debug on the
      runners, bound 800).
  * Waiting for Andreas ("later"): release 2's Windows opener stories
    (windows-opener, windows-open-executables), record-view-scroll,
    crate-publish, release-builds, release-pipeline, packages;
    release 3 user-guide-install (waits for release 2).
* **Mutants:** all of code 6's and ext 3's are done. The milestone
  notes record the runs. The scripts are in
  `untracked/mutants-2026-12-17/` (`run.sh`, `rerun.sh`) and use
  `--iterate` with timeouts appended to `caught.txt` (memory
  "mutants-iterate-pitfalls").
* **No worktrees open** except `../pathlamp-wt/verify-main` (detached
  at 9a9bb222, used by the mutants scripts).

## Next

1. One CI run of `main` per day (P96): count runs for the two stories
   above; any new failure becomes a release 2 bug story.
2. Andreas's demos, then tick the four phase 5 milestones.
3. Release 2's rest when Andreas says so.
4. Weekly stress next due 2026-12-23; the day's opus review of the
   day's merges.

## Waiting on Andreas

* **Demos, when he has time:** code 3 and git 2
  (`untracked/demos-2026-12-11.md`), code 6
  (`untracked/demos-2026-12-14.md`), ext 3
  (`untracked/demos-2026-12-16.md`). The ext 3 findings of 12-15 (the
  selection lost after `user.send_panes`; two blank lines before
  `path:line`) still want his call.
* **A list's cursor moves by screen row**, so in a results list whose
  entries wrap (long paths) `j` moves within an entry. Should lists
  move by entry? Not filed.
* **Release 2's rest, "later":** Windows opener stories,
  record-view-scroll, release builds' questions, publishing.
* **Remind him later:** README "made with AI"; copyright holder
  (himself or Ctrlmeta AB) before the first publish.
* **Decided today by the orchestrator, reported:** the content-hash
  rule for racily clean reads (watch-event-burst); the woven document
  kept by the session, model unchanged (weave-links-without-copy); a
  frame bound only in `cargo xtask bench` on a release build, a loose
  bound in `ci` (weave-links-within-a-frame).

## How to verify on this machine

* Run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`
  (Andreas, 2026-12-17; 15 was not enough). CPUs 8 and 9 are likely
  faulty. Brief agents the same.
* At most two or three story worktrees; keep 60 GB free. Today
  `main`'s `target/debug` (148 GB) was deleted to make room.
* Agents never run `cargo xtask ci`, `red`, `stress` or `cargo
  mutants`; the orchestrator runs `ci --affected` and `red` per story.
  A docs or example change also runs `ci --affected`, not only the step
  it is about (scripts-wc-macos).
* Split roles for every story with behaviour (P100). The orchestrator
  may fix a test's premise or hygiene, noted in the story.
* Merge `main` into a story branch, never rebase; explicit paths. After
  editing `ci.yml`, run `cargo test -p xtask --test workflow`.
* Pushing: the `github-private` ssh key works (pushes `ci.yml` too).
  Check `gh api user -q .login` is `andreaskalin` before every `gh`
  call; Andreas switches to `andreaskalin-rs` for his day job.
* Kill by PID only; never SIGSTOP a background job's top process; no
  stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P102). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
