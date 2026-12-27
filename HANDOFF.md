# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session, under 120 lines; never append.
What a session did goes to `plan/journal.md`, one dated entry, newest first. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-27, night. **pathlamp 0.2.0 is on crates.io** (tag `v0.2.0`, `936a5e9e`). `main` is
far ahead of it: the journal of 12-26 has what. The branch `file-links` is old and stays unmerged (windows-file-links waits for Andreas, P115).

**DO NOT PUSH ANYTHING until Andreas has published 0.2.1**: the plan and the mends describe security faults of the published 0.2.0.
Andreas answered on 12-27: yes to a 0.2.1 with all the security mends and nothing else, and yes to a notice at the same time (GitHub
and RustSec, draft in `untracked/security-2026-12-27/notice-draft.md`). Andreas publishes both. The stray test files are deleted.
* **In local `main`, verified 12-27** (full `ci` at 74b758ec): git-runs-nothing-of-a-project, project-files-looked-at-first,
  editorconfig-in-bounded-time, and with them batch-four (process-substitution-opens, red-and-a-new-helper-file).
* **tags-and-ignores-in-bounds** (worktree `tags-bounded`): tests written, an implementer of the orchestrating session is at work.
* **parser-panic-ends-nothing** (0.4 session; `main` only, 0.2.0 does not have the fault) and `patch-021-markdown`
  (0.4 session, from `release-0.2.1`: tables 94c044d9 and 57341b9b, and a limit for lines of `>`).
* **`release-0.2.1`** (worktree `release-021`, from `v0.2.0`): has the first eight commits and `CHANGELOG.md`. The orchestrating session
  joins the rest: the git mend (24 commits, apply cleanly), the rest of the file mends (`regular.rs` with `Patience` by hand),
  tags-and-ignores-in-bounds, `patch-021-markdown`, e4c0acec (CSV), 3b6f553d; then the version, `cargo xtask docs`, a last review, a full
  `ci`, `publish-check`, and the exact steps for Andreas. Every probe and test gets a HOME and XDG folders of its own.

**The security stories stay with the orchestrating session** ("Pathlamp session orchestration"); the 0.3 session is back since 08:20
UTC and has the rest of release 5. Last full `ci` of this session: 10daff0e, 12-27, 17:11 UTC.

**Two sessions work here.** The other one has 0.4; its state is in
`plan/markdown/milestone-6-diagrams-maths-images/notes.md` (its name may change: see `ListAgents`):
the worktree `../pathlamp-wt/as-written`; mermaid-diagrams, picture-capability and picture-output are in
`main`. A third session orchestrates both ("Pathlamp session orchestration") and takes questions to Andreas.
Agreed: over both sessions **one full `ci` or one series of `red` checks at a time**, asked for by message (at
a load of 107 timing tests fail); builds without debug information; the 0.4 session pushes nothing, `main`
is pushed from here; who edits `plan/README.md` says so.

**Release notes start with the next release** (Andreas, 2026-12-26): `CHANGELOG.md` and a GitHub release,
steps 2 and 6 of "A normal release" in `docs/releasing.md`. **Before a release from `main` Andreas publishes
`pathlamp-draw` by hand**, a new crate; a patch before that is cut from the tag. What a section
for 0.2.0 may say is in `plan/release/milestone-5-after-0-2/notes.md`.

**Windows and Macs:** tests that need them come from temporary branches on GitHub with one small
workflow: `untracked/tools/ci-probe` (probe2.sh pushes, probe-wait2.sh reads; `example-*.yml`,
one of them runs Apple's Terminal and takes pictures: macOS 15 only, `--background dark`).

Per story: writer, `xtask red`, implementer, diff read, opus review for the view or the
history, `main` merged in, `red` and full `ci`, merge, "Verified" paragraph, push.

## Now

* **Phases 1 to 4 (0.2) are closed.** Phase 5 (0.3) has release 4 (installing without cargo), release 5
  (after 0.2.0; **new findings go there**) and term 6 (platforms) open.
* **In progress, worktrees in `../pathlamp-wt/`:**
  * `search-far-hit` (search-shows-a-far-hit): tests written, some never compiled; the test writer compiles, sees red and commits. All
    questions are settled in the story. Its prototype (`~/.claude/jobs/73a2bd37/tmp/far-hit/prototype.patch`) is throwaway. Then `red`, an implementer, an opus review.
  * `runner-disk` (suite-fits-the-runners-disk): built, xtask's tests pass; goes into the next full `ci`, then waits for a run on GitHub.
  * `wide-cell` (wide-cell-beside-many-columns): a test writer measures first whether the story is still worth it.
  * A mutation test of pathlamp-term, stopped now, in `mutants`: `untracked/mutants-2026-12-27-term/run.sh`, 14 parts, `progress.txt`; make a file
    `stop` there before a `ci` or a series of `red`, wait for the part to end, and start it again after.
  * No report from an agent? See `git log` and `git status` in its worktree, and start a new one on the story file.
* **Ready to do, release 5:** kept-lines-are-moved, git-child-keeps-the-output (settled), first-line-copied-without-its-mark, failed-git-job-says-so, interrupt-gives-the-terminal-back, document-shared-with-the-view, large-file-parsed-beside-the-loop (contracts to settle), code-spans-after-an-open-one;
  long-list-measured, two-letter-hint-cut,
  blank-past-column-65535 (probably mended by wrap-off-in-results: test it),
  code-span-places-crlf, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor, blank-last-line-after-reload,
  heading-letter-over-reload, prompt-over-several-reloads, long-line-reload-cost, click-keeps-the-view,
  undrawn-match-in-a-tall-row, empty-list-asks-its-project, history-pane-current-line, command-line-history-kept, tmux-buffer-left-behind, tab-selects-what-is-seen,
  copy-ends-with-the-whole-pair, record-leftovers, page-down-in-a-large-markdown, switch-keeps-the-screen, prompt-over-a-record and filter-key-in-vi (last).
* **Waiting for CI runs:** copy-advice-over-ssh and the macOS part of git-waits-on-a-pipe (merged; the job `macos`); long-line-budgets-on-runners (five in a row, from the first run on
  `main` after 2026-12-25); tags-hostile-on-runners (five in a row, from run 51637303209); daily-ci-only-after-a-change (one full run, one skipped); continued-without-a-stop (a look in zellij: Andreas);
  stdin-pipe-test-macos (one on an arm64 Mac).
* **For Andreas to try:** `untracked/demos-2026-12-26.md`, ten minutes. When it suits: codegraph on
  Windows (question 15 of code 3's notes).
* **Waiting for Andreas ("later"):** release 5's record-view-scroll and the try in Ptyxis; all of
  release 4 (release-builds, release-pipeline, packages, user-guide-install); term 6's windows-file-links.

## Next

1. The above, in that order.
2. The daily opus review: only what had none before its merge (the parser's was
   done 12-26: no regression, three stories): comrak-1 (the whole upgrade), align-older-losses,
   file-named-dash, follow-hit-in-stdin, marks-after-reopen,
   changed-line-with-new-number, search-matching-linear,
   search-only-what-is-shown.
3. The ready list, in its order.
4. `cargo mutants` over release 2's and term 5's changed code: never run as a whole.
5. Weekly stress: next due 2026-12-30.
6. A change to the view or the history is reviewed **before** its merge,
   with random sequences compared with `main`: each has found something.

## How to verify on this machine (the incus container)

* Run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`,
  with `TMPDIR=/var/tmp` in front. The prefix keeps
  off the host's faulty CPUs 8 and 9. Brief agents the same.
* Andreas's `pathlamp` runs `~/devel/pathlamp/target/release/pathlamp`, the
  same path on the host: rebuild it here after merges.
* **Disk:** a `ci` without debug information takes some 50 GB; `cargo xtask red` 1 to 4 since 820164ee, and needs no turn. Start one only with 120 GB
  free, one at a time, never beside a stress run; keep 60 GB free; delete a worktree when it is
  merged. `main`'s `target/debug` may be deleted. A red check beside an implementer: in a worktree
  of its own, on fixed commits (tests may get the fixed binary otherwise).
* `python3 untracked/tools/prune.py <worktree>` deletes superseded test programs
  (20 to 50 GB each time): between a red check and the suite, never during a stress run
  (12-25).
* Agents never run `cargo xtask ci`, `red`, `stress` or `cargo mutants`; the orchestrator does, the full suite before a push.
* Split roles for every story with behaviour (P100). The orchestrator may
  fix a test's premise or hygiene, noted in the story. Agents sometimes delete tracked `.proptest-regressions` files and
  put them back: check `git status` before merging.
* Merge `main` into a story branch, never rebase; explicit paths. After editing `ci.yml`: `cargo test -p xtask --test workflow`.
* Pushing: `git push origin main` over ssh (`github-private`); the key has
  no passphrase now. `gh auth status` (only `andreaskalin`) before every `gh` call.
* A probe, and a test on a branch older than 41e9fea9, runs without `ZELLIJ*`, `TMUX*`, `KITTY_*` (the walks press `S`).
* Kill by PID only; never SIGSTOP a background job's top process.
* Andreas travels (from 12-26, some days): `red`, `ci`, stress, soak and mutants may run day and night
  until they are back, one at a time over both sessions, with a time limit. They cannot press keys here: do not wait for a demo.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  `python3 plan/check.py .`, each milestone's `notes.md`. Decisions:
  `docs/decisions.md` (next P126). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
