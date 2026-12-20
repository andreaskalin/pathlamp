# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-20, 17:40, before an upgrade and reboot of the machine.
The last CI run, 50621026059 on 8eebf349, was green in every job.
pane-close-place and the CI time limit came after it: checked on this
machine only (the full suite, at the push). Andreas's release binary has them.

## Now

* **Phase 5 (0.3): every story done.** Code 3, code 6, ext 3 and git 2
  wait only for Andreas's demos (below).
* **Two stories are under way, each committed on its branch, with a worktree
  in `../pathlamp-wt/`:**
  * **reload-while-typing** (`reload-typing`): implemented, 13 of 13 red
    commits red, reviewed: **two regressions to fix first**. They are in the
    story file on the branch, with steps. Then `ci --affected` and merge.
  * **history-pane-stale-entry** (`history-pane`): P102 decided, contract
    texts changed, tests written (bd064ba0 not yet run through `xtask red`).
    Next: the writer adds the test of the criterion "a jump from a place in
    another file", then an opus implementer.
* **Ready to do, release 2, one at a time where they share code** (most are
  in pathlamp-tui's view): panes-random-panics, search-place-mode-off,
  format-and-abort-place, reload-character-above-top,
  toc-blank-after-dir-pane, heading-step-at-last-line, reload-then-command;
  in pathlamp-layout: code-wrap-joined-cluster, table-wide-divider,
  long-line-not-ascii-heights.
* **Waiting for CI runs (no work):** long-line-budgets-on-runners, 3 of 5
  runs in a row (`long_line_budget` and `format_budget` in every job).
* **Waiting for Andreas ("later"):** release 2's windows-opener,
  windows-open-executables, record-view-scroll, crate-publish,
  release-builds, release-pipeline, packages; release 3 user-guide-install.
  Term 5's stories are all done; the milestone is not ticked.

## Next

1. **The next session is meant to run in an incus container** on the
   upgraded machine (do-release-upgrade, 2026-12-20), with these files
   shared into it. Check first, before any work:
   * `git status` and `git worktree list` in the repository and in both
     worktrees. Worktrees hold absolute paths: if the path is another in the
     container, `git worktree repair`. "Dubious ownership" means the user ids
     are not mapped; ask Andreas rather than change the owner of files.
   * `nproc` and `taskset -c 0-7,10-31 true`: the container may have other
     CPUs. CPUs 8 and 9 of the host must still be avoided.
   * cargo, git, tmux, zellij, jq and gh are there; `gh api user -q .login`;
     the ssh key (`ssh-add`, Andreas) reaches the container.
   * Build output from before may not run against another glibc: delete
     `target/` if a build script or test fails to start. Andreas's
     `pathlamp` runs `target/release/pathlamp` on the host: ask where he
     wants it built.
   * Then the full suite on `main` once, as a baseline, before any change.
2. The two stories under way, then panes-random-panics.
3. Weekly stress due 2026-12-23; the machine will have been upgraded, so
   note the kernel and toolchain with the result.
4. The opus review of the day's merges as a whole has not been done for
   2026-12-20. search-return-place and pane-close-place were reviewed
   before their merges; table-cell-width-per-run and the CI fixes were read
   by the orchestrator only.
5. A change to the view is reviewed **before** its merge, with random
   sequences compared with `main`: every review has found something.
   Probes: `untracked/probes-2026-12-20/`.

## Waiting on Andreas

* **Demos, when he has time:** code 3 and git 2
  (`untracked/demos-2026-12-11.md`), code 6
  (`untracked/demos-2026-12-14.md`), ext 3
  (`untracked/demos-2026-12-16.md`). The ext 3 findings of 12-15 (the
  selection lost after `user.send_panes`; two blank lines before
  `path:line`) still want his call.
* **A list's cursor moves by screen row**, so in a results list whose
  entries wrap (long paths) `j` moves within an entry. Should lists
  move by entry (the orchestrator recommends it)? Not filed.
* **Release 2's rest, "later":** see above.
* **Remind him later:** README "made with AI"; copyright holder
  (himself or Ctrlmeta AB) before the first publish.
* **Decided by the orchestrator with P102, reported:** `dir.open` follows
  the same rule; a history entry is never overwritten by a place in another
  file.

## How to verify on this machine

* Run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`
  (Andreas, 2026-12-17; 15 was not enough), with `TMPDIR=/var/tmp` in
  front: a Codex sandbox makes `/tmp/.git` now and then. CPUs 8 and 9 are
  likely faulty. Brief agents the same.
* At most two or three story worktrees; keep 60 GB free.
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
  P103). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
