# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-19, 20:30. The last CI run, 50495106883 on fb6b4a23,
failed on one test in `macos` (cursor-definition-index-race), fixed since.
Everything merged after it (twelve stories, most on how a reload, change
marks, options and a resize keep the reader's place) has only been checked
on this machine (`ci --affected`). Andreas's release binary is rebuilt.

## Now

* **Phase 5 (0.3): every story done.** Code 3, code 6, ext 3 and git 2
  wait only for Andreas's demos (below).
* **Phase 4 (0.2) open:** release 2 has fourteen stories open, release 3
  one. Term 5's stories are all done; the milestone is not ticked.
  * Ready to do, release 2, one at a time, as they share code:
    **search-return-place**, **pane-close-place**,
    **heading-step-at-last-line**, **reload-then-command**,
    **long-line-not-ascii-heights**.
  * Waiting for CI runs (no work), release 2:
    **cursor-definition-index-race** (tick when `cursor_definition`
    passes on `macos`) and **long-line-budgets-on-runners** (0 of 5
    runs; `long_line_budget` and `format_budget` in every job).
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

1. The next daily CI run, the first with the reload stories; then the
   stories ready to do.
2. Andreas's demos, then tick the four phase 5 milestones.
3. Release 2's rest when Andreas says so.
4. Weekly stress next due 2026-12-23. The opus reviews of
   2026-12-19 cover that day's merges but for the last fix of
   reanchor-twin-below (b9f5e1b9, the last line without an ending).
5. A review **before** the merge of a change to the view or to
   re-anchoring: on 2026-12-19 the reviews found four regressions that
   the tests had missed, three of them already on `main`. Probes: `untracked/review-probes-2026-12-19*/`.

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
