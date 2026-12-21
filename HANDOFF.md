# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-21, before the move to an incus container. No story is under
way, there is no story worktree or branch, and everything is pushed. The full
suite was green on this machine (Ubuntu 26.04.1, rustc 1.98.1) for both
stories merged today; GitHub's CI has not run on them yet.

## Now

* **Phase 5 (0.3): every story done.** Code 3, code 6, ext 3 and git 2
  wait only for Andreas's demos (below).
* **Done today:** reload-while-typing, and history-pane-stale-entry with P102
  (opening another file is a jump) and P103 (closing a document that cannot
  be opened again removes its history entries).
* **Ready to do, release 2, one at a time where they share code** (most are
  in pathlamp-tui's view): panes-random-panics, history-closed-corners (older
  or very rare cases left by today's reviews; one stops the session),
  typed-place-after-resize, marks-behind-help-test-race (it also hung once,
  for an hour, inside `xtask red`), search-place-mode-off,
  format-and-abort-place, reload-character-above-top,
  toc-blank-after-dir-pane, heading-step-at-last-line, reload-then-command;
  in pathlamp-layout: code-wrap-joined-cluster, table-wide-divider,
  long-line-not-ascii-heights.
* **Waiting for CI runs (no work):** long-line-budgets-on-runners, 3 of 5
  runs in a row (`long_line_budget` and `format_budget` in every job).
* **crate-publish: Andreas wants 0.1.0 on crates.io** (2026-12-21). First his answers on
  the copyright holder and the README (below), then his go-ahead and token: a
  published version cannot be taken back.
* **Waiting for Andreas ("later"):** release 2's windows-opener,
  windows-open-executables, record-view-scroll, release-builds,
  release-pipeline, packages; release 3 user-guide-install.
  Term 5's stories are all done; the milestone is not ticked.

## Next

1. **The next session is meant to run in an incus container** on the
   upgraded machine, with these files shared into it. Check first, before any
   work:
   * `git status` and `git worktree list` in the repository. "Dubious
     ownership" means the user ids are not mapped; ask Andreas rather than
     change the owner of files.
   * `untracked/` is there: it holds the demos and is not in git, so a fresh
     clone lacks it.
   * `nproc` and `taskset -c 0-7,10-31 true`: the container may have other
     CPUs. CPUs 8 and 9 of the host must still be avoided.
   * cargo, git, tmux, zellij, jq and gh are there; `gh api user -q .login`;
     the ssh key reaches the container (Andreas runs `ssh-add
     ~/.ssh/id_ed25519-github` after each reboot).
   * Build output from the host may not run against another glibc: delete
     `target/debug` if a build script or test fails to start. Andreas's
     `pathlamp` runs `target/release/pathlamp` on the host: ask where he
     wants it built.
   * Then the full suite on `main` once, as a baseline, before any change.
2. Andreas's questions, demos and crate-publish (below), then
   panes-random-panics.
3. Weekly stress due 2026-12-23; the machine has been upgraded, so
   note the kernel and toolchain with the result.
4. Not reviewed as a whole: table-cell-width-per-run and the CI fixes of
   2026-12-20, read by the orchestrator only; the last fix of today
   (`Open::close` goes to the entry), read by the orchestrator only.
5. A change to the view is reviewed **before** its merge, with random
   sequences compared with `main`: every review has found something.
   Probes: `untracked/probes-2026-12-20/` and `probes-2026-12-21/`.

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
* **Before the first publish:** README "made with AI"; copyright holder
  (himself or Ctrlmeta AB).
* **May we tidy?** 19 local branches that are merged, and a stash of
  2026-12-17 (28 lines in `implicit_links_budget.rs`, not checked).
* **Decided by the orchestrator with P103, to report:** closing the help, a
  list or a git page also returns to the place it was opened from.
* **Decided by the orchestrator with P102, reported:** `dir.open` follows
  the same rule; a history entry is never overwritten by a place in another
  file.

## How to verify on this machine

* Run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`
  (Andreas, 2026-12-17; 15 was not enough), with `TMPDIR=/var/tmp` in
  front: a Codex sandbox makes `/tmp/.git` now and then. CPUs 8 and 9 are
  likely faulty. Brief agents the same.
* At most two story worktrees; keep 60 GB free. A worktree grew to 90 GB
  today, mostly through `xtask red`: delete its `target/debug` between steps.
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
  P104). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
