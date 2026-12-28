# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session, under 120 lines; never append.
What a session did goes to `plan/journal.md`, one dated entry, newest first. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-28, 14:50 UTC. **pathlamp 0.2.2 is on crates.io** (tag `v0.2.2`, `f3203e12`), its notice GHSA-9rq2-mxqr-fxr7 is public;
0.2.1 is only a tag; RustSec gets no notice. `main` is far ahead: the journal of 12-26 has what. The branch `file-links` is old and stays
unmerged (windows-file-links waits for Andreas, P115).

**`main` may be pushed again** (Andreas, 2026-12-28): only `main`, no tags. 0.2.2 still has the fault of table-padding-cost (one very wide table cell: 128 kB take
1.3 GB); the notice, the release notes and `CHANGELOG.md` name it, and 0.3 brings the mend. Pushed 12-28 with GitHub's run after it: see how that ended.
* `release-0.2.2` and the worktree `release-021` are the orchestrating session's, do not touch. `CHANGELOG.md` has 0.2.1 and 0.2.2.
* Every probe and test gets a HOME and XDG folders of its own.

**The security stories stay with the orchestrating session** ("Pathlamp session orchestration"); the 0.3 session is back since 08:20
UTC and has the rest of release 5. Last full `ci` of this session: a8808e36, 12-28, 14:38 UTC.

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

The orchestrator's scripts (red checks, full `ci`, cargo for agents, filing a story, reading GitHub's logs): `untracked/tools/orchestrator`.
Per story: writer, `xtask red`, implementer, diff read, opus review for the view or the
history, `main` merged in, `red` and full `ci`, merge, "Verified" paragraph, push.

## Now

* **Phases 1 to 4 (0.2) are closed.** Phase 5 (0.3) has release 4 (installing without cargo), release 5
  (after 0.2.0; **new findings go there**) and term 6 (platforms) open.
* **In progress, worktrees in `../pathlamp-wt/`:**
  * `musl-pipe` (now branch `rel5-batch8`: `rel5-musl-pipe`, new-pipe-known-under-musl, and `rel5-kept-lines`, kept-lines-are-moved, joined): both read and approved; a slide takes a third of the time. `rel5-pane-click` joins it after its review; then the full `ci`, merge, push `main`. It also has mends of tests for the Macs.
  * `pane-click` (branch `rel5-pane-click`, pane-click-keeps-its-listing): built (c3b568511), red proven, read; an opus review runs, in `pane-review` and `pane-review-base`, which then looks at the two reload stories merged on 12-28.
  * `kept-lines` (now branch `rel5-formatting-word`, formatting-word-on-the-status-line): the test writer (sonnet).
  * Merged 12-28 (1273c877, `ci` 13,931 passed) and not pushed yet: click-keeps-the-view, undrawn-match-in-a-tall-row, links-after-a-reload-while-looked-for, outline-after-a-reload-while-parsed.
    The last two go to the daily opus review.
  * github-run-is-green: 52295386138 (051338d8) ended with linux-musl (new-pipe-known-under-musl) and, on both Macs, two tests: one mended in `rel5-musl-pipe`; open is
    the command that stands still after `q` (its test tells more in the next run). 52301517915 the same two, and once on its Intel Mac
    `sighup_ends_a_viewer_whose_terminal_takes_nothing` (over 8 s; its test tells more now too). A new run after the next push.
  * A mutation test of pathlamp-term, stopped now, in `mutants`: `untracked/mutants-2026-12-27-term/run.sh`, 14 parts, `progress.txt`; make a file
    `stop` there before a `ci` or a series of `red`, wait for the part to end, and start it again after.
  * No report from an agent? See `git log` and `git status` in its worktree, and start a new one on the story file.
* **Ready to do, release 5:** large-file-parsed-beside-the-loop with large-file-answers-a-script, large-file-read-again (P128, designed),
  long-list-measured, blank-past-column-65535 (probably mended by wrap-off-in-results: test it),
  back-to-the-row-in-a-changed-file, lower-screen-keeps-cursor,
  heading-letter-over-reload, prompt-over-several-reloads, long-line-reload-cost,
  copy-ends-with-the-whole-pair, record-leftovers, page-down-in-a-large-markdown, switch-keeps-the-screen, prompt-over-a-record and filter-key-in-vi (last).
* **Waits for comrak 1.5.0** (mended there): code-spans-after-an-open-one.
* **Waiting for CI runs:** suite-fits-the-runners-disk (merged; the three Linux jobs); copy-advice-over-ssh and the macOS part of git-waits-on-a-pipe and git-child-keeps-the-output (merged; the job `macos`); long-line-budgets-on-runners (five in a row, from the first run on
  `main` after 2026-12-25); tags-hostile-on-runners (five in a row, from run 51637303209); daily-ci-only-after-a-change (one full run, one skipped); continued-without-a-stop (a look in zellij: Andreas);
  stdin-pipe-test-macos (one on an arm64 Mac).
* **For Andreas to try:** `untracked/demos-2026-12-26.md`, ten minutes. When it suits: codegraph on
  Windows (question 15 of code 3's notes).
* **Questions for Andreas:** none open. Answered 12-28: P128, a large file is shown as plain text while it is parsed, with `reading…` on the status line.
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
5. Weekly stress: next due 2026-12-30. Watch `format_large_job.rs`: it stalled once under load on 12-27, unexplained (each test has a real file watcher). And three that failed together once in the red check of d013d4b5
   (12-28, evidence lost), and never since in 2,100 cases and 78 runs on two crowded cores: `a_walk_without_a_move_ends_as_a_view_opened_now`, `what_is_kept_when_drawings_come_is_what_a_fresh_layout_makes`, `enter_held_down_in_the_list_sends_once_and_follows_no_link`.
6. A change to the view or the history is reviewed **before** its merge,
   with random sequences compared with `main`: each has found something.

## How to verify on this machine (the incus container)

* Run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`,
  with `TMPDIR=/var/tmp` in front. The prefix keeps
  off the host's faulty CPUs 8 and 9. Every probe and script under `prlimit --as` 4 GB and a timeout, big files in /var/tmp. Brief agents the same.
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
  `docs/decisions.md` (next P129). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
