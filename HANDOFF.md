# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session, under 120 lines; never append.
What a session did goes to `plan/journal.md`, one dated entry, newest first. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-27, night. **pathlamp 0.2.0 is on crates.io** (tag `v0.2.0`, `936a5e9e`). `main` is
far ahead of it: the journal of 12-26 has what. The last full `ci`
passed at `b49e7230`, which is `main` but for `plan/`. The branch
`file-links` is old and stays unmerged (windows-file-links waits for Andreas, P115).

**DO NOT PUSH ANYTHING (from 2026-12-27, 01:10) until Andreas has answered**, neither `main` nor a 0.2.1 branch: a security
fault of the published 0.2.0 (story project-files-looked-at-first) is described in the plan and in its mend. Asked through
the orchestrating session: a 0.2.1 from the tag with only that mend? To prepare for it, all local: the mend on `main`, a branch
`release-0.2.1` from `v0.2.0`, a full `ci` on it, and the exact steps for Andreas to publish. No tag, no publishing.

**Two sessions work here.** The other one has 0.4; its state is in
`plan/markdown/milestone-6-diagrams-maths-images/notes.md` (its name may change: see `ListAgents`):
the worktree `../pathlamp-wt/as-written`; mermaid-diagrams, picture-capability and picture-output are in
`main`. A third session orchestrates both ("Pathlamp session orchestration") and takes questions to Andreas.
Agreed: over both sessions **one full `ci` or one series of `red` checks at a time**, asked for by message (at
a load of 107 timing tests fail); builds without debug information; the 0.4 session pushes nothing, `main`
is pushed from here; who edits `plan/README.md` says so.

**Release notes start with the next release** (Andreas, 2026-12-26): `CHANGELOG.md` and a GitHub release,
steps 2 and 6 of "A normal release" in `docs/releasing.md`. **Before a release from `main` Andreas publishes
`pathlamp-draw` by hand**, a new crate; a patch before that is cut from the tag. It may get a section for 0.2.0 too: a viewer on Windows; `E` opens the
editor (P117); `/` takes a regular expression, and `/^$` finds empty lines; bookmarks and search
history of 0.1.x on Windows are not found again; a configuration under `HOME\.config` there moves to
`%APPDATA%\pathlamp`; more file types are refused by `user.open_with` there, and a link or a short
name to one; links to files are no longer the terminal's there (P115); the fault in 0.1.0 that
windows-open-runs-nothing mended.

**Windows and Macs:** tests that need them come from temporary branches on GitHub with one small
workflow: `untracked/tools/ci-probe` (probe2.sh pushes, probe-wait2.sh reads; `example-*.yml`,
one of them runs Apple's Terminal and takes pictures: macOS 15 only, `--background dark`).

Per story: writer, `xtask red`, implementer, diff read, opus review for the view or the
history, `main` merged in, `red` and full `ci`, merge, "Verified" paragraph, push.

## Now

* **Phases 1 to 4 (0.2) are closed.** Phase 5 (0.3) has release 4 (installing without cargo), release 5
  (after 0.2.0; **new findings go there**) and term 6 (platforms) open.
* **In progress, worktrees in `../pathlamp-wt/`:**
  * `batch` (branch batch-three): further-rows-of-a-record (reviewed, mended) and table-rows-as-pieces, both done and read. Left: `red`
    (85eed8d4 94e63773 857f8e62 40d86ee1 3789ae53 27850a7d 3aa94f7a 3914c6cb 74874e62 fdea8d35; three of further-rows, 55f26454 d427a483
    e2f34858, are proven by hand, for `39431836` before them left a unit test module that does not compile), `ci`, merge.
  * `large-tables` (large-tables-open, on top of `batch`): a test writer is at work.
  * A mutation test of pathlamp-term runs in `mutants`: `untracked/mutants-2026-12-27-term/run.sh`, 14 parts, `progress.txt`; make a file
    `stop` there before a `ci` or a series of `red`, wait for the part to end, and start it again after.
  * `pipes` (process-substitution-opens): **done**, reviewed, mended and read. Left: `red` (b5daf330 48c07dda f58c98b8 6fb07733 c5606ea6
    483ff33c 97a499e9 3c6204c0 190aa458 ff9793cc 46988df6 ba71f9c9), `main` merged in, `ci` (with the security story), merge.
  * No report from an agent? See `git log` and `git status` in its worktree, and start a new one on the story file.
* **Ready to do, release 5:** **project-files-looked-at-first** (security, see above; on top of `pipes`; worktree `project-files`, an
  opus implementer is at work; what a 0.2.1 takes are its first commits, in pathlamp-platform and pathlamp-fs); large tables, in this order: plain-cell-costs-little, wide-cell-beside-many-columns, large-file-parsed-beside-the-loop (a contract to settle);
  long-list-measured, two-letter-hint-cut,
  blank-past-column-65535 (probably mended by wrap-off-in-results: test it),
  code-span-places-crlf, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor, blank-last-line-after-reload,
  heading-letter-over-reload, prompt-over-several-reloads, long-line-reload-cost, click-keeps-the-view,
  undrawn-match-in-a-tall-row, empty-list-asks-its-project, history-pane-current-line, command-line-history-kept, tmux-buffer-left-behind, tab-selects-what-is-seen,
  copy-ends-with-the-whole-pair, record-leftovers, red-and-a-new-helper-file, page-down-in-a-large-markdown, switch-keeps-the-screen, prompt-over-a-record and filter-key-in-vi (last).
* **Waiting for CI runs:** long-line-budgets-on-runners (five in a row, from the first run on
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
* **Disk:** a `ci` without debug information takes some 50 GB, a `red` as much. Start one only with 120 GB
  free, one at a time, never beside a stress run; keep 60 GB free; delete a worktree when it is
  merged. `main`'s `target/debug` may be deleted. A red check beside an implementer: in a worktree
  of its own, on fixed commits (tests may get the fixed binary otherwise).
* `python3 untracked/tools/prune.py <worktree>` deletes superseded test programs
  (20 to 50 GB each time): between a red check and the suite, never during a stress run
  (12-25).
* Agents never run `cargo xtask ci`, `red`, `stress` or `cargo mutants`;
  the orchestrator runs them, the full suite before a push.
* Split roles for every story with behaviour (P100). The orchestrator may
  fix a test's premise or hygiene, noted in the story. Agents sometimes delete tracked `.proptest-regressions` files and
  put them back: check `git status` before merging.
* Merge `main` into a story branch, never rebase; explicit paths. After
  editing `ci.yml`, run `cargo test -p xtask --test workflow`.
* Pushing: `git push origin main` over ssh (`github-private`); the key has
  no passphrase now. `gh auth status` (only `andreaskalin`) before every `gh` call.
* Kill by PID only; never SIGSTOP a background job's top process.
* Andreas travels (from 12-26, some days): `red`, `ci`, stress, soak and mutants may run day and night
  until they are back, one at a time over both sessions, with a time limit. They cannot press keys here: do not wait for a demo.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  `python3 plan/check.py .`, each milestone's `notes.md`. Decisions:
  `docs/decisions.md` (next P124). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
