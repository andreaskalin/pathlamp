# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session, under 120 lines; never append.
What a session did goes to `plan/journal.md`, one dated entry, newest first. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-30, 12:36 UTC. **pathlamp 0.2.2 is on crates.io** (tag `v0.2.2`, `f3203e12`), its notice GHSA-9rq2-mxqr-fxr7 is public;
0.2.1 is only a tag; RustSec gets no notice. `main` is far ahead: the journal of 12-26 has what. The branch `file-links` is old and stays
unmerged (windows-file-links waits for Andreas, P115).

**`main` may be pushed again** (Andreas, 2026-12-28): only `main`, no tags. 0.2.2 still has the fault of table-padding-cost (one very wide table cell: 128 kB take
1.3 GB); the notice, the release notes and `CHANGELOG.md` name it, and 0.3 brings the mend. Pushed last: 5e62344a on 12-29 (what a full `ci` covers); GitHub's run 52557251391 is of it.
* The branch `release-0.2.2` is the tag `v0.2.2`; its worktree is gone. `CHANGELOG.md` has 0.2.1 and 0.2.2.
* Every probe and test gets a HOME and XDG folders of its own.

**The security stories (term 6: no-contact-through-links, panic-text-is-plain; the two before them are merged) are this session's from 12-30**; the orchestrating session has ended. Last full `ci`: 9c2ae498, 12-30, 14,769 passed, whose code is `main` with record-of-empty-cells and the images merged (4f29ee906); not pushed (the question on c642fa30 below).

**Two sessions work here.** The other one has 0.4; its state is in
`plan/markdown/milestone-6-diagrams-maths-images/notes.md` (its name may change: see `ListAgents`):
the worktree `../pathlamp-wt/as-written`; mermaid-diagrams, picture-capability and picture-output are in
`main`. A third session, "pathlamp orchestrator", guides Andreas through the demos (12-30): it reports findings by message and edits nothing. Else there is none (12-29): questions, releases and security matters go to Andreas directly, here.
The report mathra issue 317 had no answer on 12-29; if one comes, draft a reply that Andreas reads first.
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
Per story: implementer (risky stories: writer and `xtask red` first), diff read, opus review for the view or the
history, `main` merged in, `red` and `ci --affected`, merge, "Verified" paragraph; full `ci` on `main`, push.

## Now

The large file is merged, opening (81f87822) and reading again (9a98e753). The 0.4 session runs its stress run from 12:00 UTC; after it comes the weekly one on `main`. It is told before a full `ci` or a stress run.

* **Phases 1 to 4 (0.2) are closed.** Phase 5 (0.3) has release 4 (installing without cargo), release 5
  (after 0.2.0; **new findings go there**) and term 6 (platforms) open.
* **In progress, worktrees in `../pathlamp-wt/`:**
  * All merges of 12-28 and 12-29 (up to 0071fee2) are reviewed and ticked.
  * github-run-is-green: run 52557251391 (5e62344a) is green but for one time limit on the Intel Mac (`document_held_once.rs`), mended in `main` with the two before; `macos-arm64` had no machine. Next: a run after the next push.
  * A mutation test of pathlamp-term, stopped now, in `mutants`: `untracked/mutants-2026-12-27-term/run.sh`, 14 parts, `progress.txt`; make a file
    `stop` there before a `ci` or a series of `red`, wait for the part to end, and start it again after.
  * No report from an agent? See `git log` and `git status` in its worktree, and start a new one on the story file.
* **In work:** the weekly stress run on `main` (from 12:36 UTC, `untracked/stress-2026-12-30.txt`, worktree `stress`), and panic-text-is-plain (term 6, `../pathlamp-wt/panic-text`, branch `term6-panic-text`): tests written, the mend being made; `red` and `ci` after the stress run.
* **Ready to do, release 5:** hit-in-a-path-with-a-hash-sign (in work, `../pathlamp-wt/hash-paths`), send-takes-whole-lines (matters to Andreas), less-profile-copies-a-mouse-selection, empty-filter-line-shows-the-whole-file, cursor-line-seen-on-an-empty-line, empty-entry-seen-in-a-selection, pane-list-names-its-columns, pane-list-matches-what-it-shows, filtered-hits-open-their-files, selection-in-the-help-is-copied, typed-command-keeps-its-message, follow-moves-to-the-second-write, marks-in-the-record-view, highlights-stay-when-a-stream-grows, marks-of-a-wholly-changed-file, long-line-formatted-in-less-memory, long-list-measured,
  back-to-the-row-in-a-changed-file, lower-screen-keeps-cursor,
  heading-letter-over-reload, prompt-over-several-reloads, long-line-reload-cost,
  page-down-in-a-large-markdown, exchange-in-scrolled-markdown, switch-keeps-the-screen, prompt-over-a-record and filter-key-in-vi (last).
* **Waits for comrak 1.5.0** (mended there): code-spans-after-an-open-one.
* **Waiting for CI runs** (not yet compared with the runs 52527951512 and 52557251391, whose Linux jobs and `macos` ran whole; do that and tick what holds): suite-fits-the-runners-disk (merged; the three Linux jobs); copy-advice-over-ssh and the macOS part of git-waits-on-a-pipe and git-child-keeps-the-output (merged; the job `macos`); long-line-budgets-on-runners (five in a row, from the first run on
  `main` after 2026-12-25); tags-hostile-on-runners (five in a row, from run 51637303209); daily-ci-only-after-a-change (one full run, one skipped); continued-without-a-stop (a look in zellij: Andreas);
  stdin-pipe-test-macos (one on an arm64 Mac).
* **For Andreas to try:** `untracked/demos-2026-12-26.md`, ten minutes; then `demos-pictures-2026-12-28.md` (kitty and zellij), `demos-arrows-2026-12-26.md` (asks about
  the light theme), and `demos-written-`, `demos-copy-`, `demos-search-colours-`, `demos-formulas-*`. He may delete his private repository `pathlamp-private-check`. When it suits: codegraph on
  Windows (question 15 of code 3's notes).
* **Questions for Andreas:** may c642fa30 (term 6, socket-answers-escaped: a low fault that 0.2.2 has too; mended in `main` 12-30) be pushed before a release has the mend (the rule after P125)? Asked 12-29 and 12-30. **Until then push nothing that holds c642fa30.** Answered 12-29: the weekly stress run may run in the afternoon; `main` was pushed with P129 as it stands. Shall `y` after `V` copy whole lines too, as `S` is to (P130)? Put to him by "pathlamp orchestrator" (12-30), and with it what a click does to a `V` or `v` selection: today it stretches it, at the release, and so does the wheel (a question of its own; seen in tmux with `3 G V` and `sel.get`; perhaps why his second `S` sent `log.txt:2`), in vim it ends it. No story before he answers.
* **Waiting for Andreas ("later"):** release 5's record-view-scroll and the try in Ptyxis; all of
  release 4 (release-builds, release-pipeline, packages, user-guide-install); term 6's windows-file-links.

## Next

1. The above, in that order.
2. The daily opus review: only what had none before its merge. Left: comrak-1 (the whole upgrade; the parser itself was done 12-26). The other seven were read on 12-30: three stories, and nothing wrong in their own code.
3. The ready list, in its order.
4. `cargo mutants` over release 2's and term 5's changed code: never run as a whole.
5. Weekly stress: next due 2026-12-30, in the afternoon (Andreas, 12-29). Watch `format_large_job.rs`: it stalled once under load on 12-27, unexplained (each test has a real file watcher). And three that failed together once in the red check of d013d4b5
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
* Split roles only for risky stories (P129, `docs/execution-guide.md`); "Split roles (P100)" in other story files no longer holds. The orchestrator may
  fix a test's premise or hygiene, noted in the story. Agents sometimes delete tracked `.proptest-regressions` files and
  put them back: check `git status` before merging.
* Merge `main` into a story branch, never rebase; explicit paths. After editing `ci.yml`: `cargo test -p xtask --test workflow`.
* Pushing: `git push origin main` over ssh (`github-private`); the key has
  no passphrase now. `gh auth status` (only `andreaskalin`) before every `gh` call.
* A probe, and a test on a branch older than 41e9fea9, runs without `ZELLIJ*`, `TMUX*`, `KITTY_*` (the walks press `S`).
* Kill by PID only; never SIGSTOP a background job's top process.
* Heavy runs (stress, soak, mutants) in the afternoon only (Andreas, 12-29), one at a time over both sessions, with a time limit. Do not wait for a demo.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  `python3 plan/check.py .`, each milestone's `notes.md`. Decisions:
  `docs/decisions.md` (next P130). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
