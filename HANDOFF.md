# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session, under 120 lines; never append.
What a session did goes to `plan/journal.md`, one dated entry, newest first. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-30, 12:36 UTC. **pathlamp 0.2.2 is on crates.io** (tag `v0.2.2`, `f3203e12`), its notice GHSA-9rq2-mxqr-fxr7 is public;
0.2.1 is only a tag; RustSec gets no notice. `main` is far ahead: the journal of 12-26 has what. The branch `file-links` is old and stays
unmerged (windows-file-links waits for Andreas, P115).

**`main` may be pushed again** (Andreas, 2026-12-28), no tags, and **story branches for a test on GitHub** (12-31, P141: `docs/execution-guide.md`); `release-0.3` only when he has said so. 0.2.2 still has the fault of table-padding-cost (one very wide table cell: 128 kB take
1.3 GB); the notice, the release notes and `CHANGELOG.md` name it, and 0.3 brings the mend. Pushed last: 12928ff45 on 12-30, by Andreas himself; its code is what the full `ci` at 6a03298d8 covers. GitHub's run 52557251391 is of the push before.
* The branch `release-0.2.2` is the tag `v0.2.2`; its worktree is gone. `CHANGELOG.md` has 0.2.1 and 0.2.2.
* Every probe and test gets a HOME and XDG folders of its own.

**The security stories of term 6 are this session's from 12-30**; no-contact-through-links is left. Last full `ci`: 6a03298d8, 12-30, 14,833 passed, whose code is `main` with the four stories merged; pushed 12-30.

**Two sessions work here.** The other one has 0.4; its state is in
`plan/markdown/milestone-6-diagrams-maths-images/notes.md` (its name may change: see `ListAgents`):
the worktree `../pathlamp-wt/as-written`; mermaid-diagrams, picture-capability and picture-output are in
`main`. A third session, "pathlamp orchestrator", guides Andreas through the demos (12-30): it reports findings by message, and wrote the plan of 0.6 (own keys and behaviour, P135). Else there is none (12-29): questions, releases and security matters go to Andreas directly, here.
The report mathra issue 317 had no answer on 12-29; if one comes, draft a reply that Andreas reads first.
**From 12-31 "pathlamp 0.5" works too**: three stories of code 4 (language servers: lsp-transport, lsp-lifecycle, server-table) on the branch `code4-language-servers`,
in `/ext/andreas/devel-tmp/pathlamp-wt/lsp`. Nothing of it is merged before the branch `release-0.3` exists (P140); one builder, `-j 6`; it asks for its turn as the others do, and 0.3 goes first.
Agreed: over all pathlamp sessions **one full `ci` or one series of `red` checks at a time**, asked for by message (at
a load of 107 timing tests fail); builds without debug information; the other sessions push test branches only, `main`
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

The large file is merged, opening (81f87822) and reading again (9a98e753). The 0.4 session is told before a full `ci` or a stress run.

* **Phases 1 to 4 (0.2) are closed.** Phase 5 (0.3) has release 5
  (after 0.2.0; new findings go to 0.7, P138) and term 6 (platforms) open.
* **In progress, worktrees in `../pathlamp-wt/`:**
  * All merges of 12-28 and 12-29 (up to 0071fee2) are reviewed and ticked.
  * github-run-is-green: run 52557251391 (5e62344a) is green but for one time limit on the Intel Mac (`document_held_once.rs`), mended in `main` with the two before; `macos-arm64` had no machine. Next: look at the first run of 12928ff45.
  * A mutation test of pathlamp-term, stopped now, in `mutants`: `untracked/mutants-2026-12-27-term/run.sh`, 14 parts, `progress.txt`; make a file
    `stop` there before a `ci` or a series of `red`, wait for the part to end, and start it again after.
  * No report from an agent? See `git log` and `git status` in its worktree, and start a new one on the story file.
* **In work:** send-takes-whole-lines (P130; `rel5-whole-lines`, in `../pathlamp-wt/hash-paths`): built, with my two changes (the record view takes values, a triple click is a line). Reviewed; **next:** the five mends at the end of the story (agent, test-first), `git merge main`, the contract texts for `sel.get` (`taken?`), `sel.yank`, `user.send` and `sel.start` into `docs/command-signatures.md` (in the story), the red checks (4 now), `ci --affected`, merge, a demo, a release build. Then click-ends-a-selection (split roles; what zellij and tmux send is in the story).
  The 0.4 session runs its stress on 12-31 from 12:00 UTC: no `ci` or `red` here then, and one builder on cores 1-7 and 10-15.
* **Ten stories of release 5 outside the viewer are the 0.4 session's** (12-31, Andreas wants 0.3 first): ignore-line-not-utf8, list-rules-beside-the-loop, ignore-rules-as-git-reads-them, batch-waits-for-a-job, git-in-a-name-not-utf8, diff-of-a-renamed-file-only, footnote-in-deep-emphasis-is-shown, nul-is-no-white-space, scripts-keep-to-themselves, document-in-a-directory-made-again.
* **Ready to do, release 5:** moving-on-ends-the-choice-of-a-link (decided by Andreas), cursor-line-seen-on-an-empty-line, empty-entry-seen-in-a-selection, pane-list-names-its-columns, pane-list-matches-what-it-shows, filtered-hits-open-their-files, selection-in-the-help-is-copied, typed-command-keeps-its-message, follow-moves-to-the-second-write, highlights-stay-when-a-stream-grows, heading-letter-over-reload, requests-never-hold-the-viewer, rows-share-their-prefixes; term 6: no-contact-through-links, lifecycle-half-entered.
* **0.4 is small now** (P144): markdown 6, core 7 (its first four stories are tests; the four of the reader's place wait for `release-0.3`) and tui 13 (line numbers). Tui 10, core 6 and core 8 are in 0.7. **0.3 goes first, and 0.5 is paused for it** (P146). 0.6 begins with a study (P145).
* **`release-0.3` is made when the last story of 0.3 is merged** (P140, `docs/releasing.md`); `main` is then free for 0.4 and 0.5, and a mend made on the branch is merged into `main`.
* **Moved to 0.7** (P136, 12-31; not to be started): release 4 whole, record-view-scroll, prompt-over-a-record, switch-keeps-the-screen, filter-key-in-vi, code-spans-after-an-open-one (waits for comrak 1.5.0), windows-file-links, putty-recognised. What is open when 0.3 is published goes there too, not to 0.4.
  17 more on 12-31 (P138): they are in release 6 and term 7. **A new finding goes there too**, unless it is a security fault, loses data, crashes, freezes the viewer in normal use, or breaks what worked in 0.2.2.
* **Waiting for CI runs** (not yet compared with the runs 52527951512 and 52557251391, whose Linux jobs and `macos` ran whole; do that and tick what holds): suite-fits-the-runners-disk (merged; the three Linux jobs); copy-advice-over-ssh and the macOS part of git-waits-on-a-pipe and git-child-keeps-the-output (merged; the job `macos`); long-line-budgets-on-runners (five in a row, from the first run on
  `main` after 2026-12-25); tags-hostile-on-runners (five in a row, from run 51637303209); daily-ci-only-after-a-change (one full run, one skipped); continued-without-a-stop (a look in zellij: Andreas);
  stdin-pipe-test-macos (one on an arm64 Mac).
* **For Andreas to try:** `untracked/demos-2026-12-26.md`: how far he is stands in `untracked/demos-progress-2026-12-30.md`; next the end of section 10, section 22, and section 6 of the pictures. Then `demos-pictures-2026-12-28.md` (kitty and zellij), `demos-arrows-2026-12-26.md` (asks about
  the light theme), and `demos-written-`, `demos-copy-`, `demos-search-colours-`, `demos-formulas-*`. He may delete his private repository `pathlamp-private-check`. When it suits: codegraph on
  Windows (question 15 of code 3's notes).
* **Questions for Andreas:** none open. c642fa30 (socket-answers-escaped, a low fault that 0.2.2 has too) went out with his push of 12-30. Answered 12-29: the weekly stress run may run in the afternoon; `main` was pushed with P129 as it stands.
* **Waiting for Andreas ("later"):** the try in Ptyxis (vte-terminals).

## Next

1. The above, in that order.
2. The daily opus review: only what had none before its merge. Nothing is left: comrak-1, the last, was read on 12-30 (two old faults, both filed).
3. The ready list, in its order.
4. `cargo mutants` over release 2's and term 5's changed code: never run as a whole.
5. Weekly stress: next due 2027-01-06, in the afternoon (Andreas, 12-29). On 12-30 four hours gave 3 of 10 rounds beside two builders; 3 failures, all of tests that did not wait for a large file, mended. Watch `format_large_job.rs`: it stalled once under load on 12-27, unexplained (each test has a real file watcher). And three that failed together once in the red check of d013d4b5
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
  merged. The limits are for the disk the worktree is on (`df -h .` there); tests also write to `/var/tmp`, on the disk of `/home`. `main`'s `target/debug` may be deleted. A red check beside an implementer: in a worktree
  of its own, on fixed commits (tests may get the fixed binary otherwise).
* **New worktrees go on the 4 TB disk** (12-31): `git worktree add --lock --reason "on /ext" /ext/andreas/devel-tmp/pathlamp-wt/NAME -b BRANCH`.
  The lock keeps `git worktree prune`, which `xtask red` runs, from forgetting it when the disk is not mounted; `git worktree unlock` before `remove`.
  `../pathlamp-wt/` is still the old place: give full paths in briefs. The old worktrees finish where they are, and `main` stays. That disk may be emptied: commit often, keep notes here.
  Is the folder missing, ask Andreas and do not make it. One `ci` or `red` series at a time over both sessions still holds.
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
  `docs/decisions.md` (next P142). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
