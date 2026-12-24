# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-24, before noon. Merged and pushed today: column-kept,
search-repeats, typed-and-reloaded-place, made-with-ai (`bbc6ea02`).

**0.1.0 is about to be published: no code goes to `main` until Andreas has run
the publish loop** (work goes on in branches; plan and handoff commits are kept
local). The candidate is `bbc6ea02`: full suite, publish dry run and trial
install passed. CI run 51561997530 on it: all green but macOS, which got no
machine. macOS runs on temporary branches (`ci-macos-probe`: `bbc6ea02` on four
machine types; `ci-macos-probe-2`: the corrected test; delete both branches when
they are read). arm64: 850 of 851 test programs passed, the one left is a race in
a test (stdin-pipe-test-macos). Wanted before the go-ahead: one Mac all green.

**To merge after the publish**, in `../pathlamp-wt/`: `resize-keeps-match`
(reviewed, nothing to stop it; red check and suite: see its story) and
`stdin-pipe-test` (a test only).

Per story: test writer (sonnet), `xtask red`, implementer, diff read, opus
review for the view or the history, `main` merged in, `xtask red` and full
`xtask ci`, merge, tick with a "Verified" paragraph, push, worktree removed,
release binary rebuilt.

## Now

* **Phase 5 (0.3): every story done;** four milestones wait for demos.
* **Ready to do, release 2** (filed 2026-12-24): search-takes-a-pattern (`/` as
  a regular expression; Andreas is told and may say no), red-killed-leaves-builds,
  long-line-reload-cost, prompt-over-several-reloads;
  heading-letter-over-reload, changed-line-with-new-number; after
  resize-keeps-match: panes-keep-match, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor.
* **Waiting for CI runs (no work):** long-line-budgets-on-runners (3 of 5
  runs in a row), tags-hostile-on-runners (0 of 5). The runs of 12-22 and
  12-23 are not counted: GitHub gave no macOS machine (last run 12-21).
* **crate-publish:** see above. Then he runs step 4 of `docs/releasing.md`.
* **Waiting for Andreas ("later"):** release 2's windows-opener,
  windows-open-executables, record-view-scroll, release-builds,
  release-pipeline, packages; release 3 user-guide-install.

## Next

1. The CI run, then tell Andreas the commit. After the publish: the install test,
   the tag at his word, trusted publishing (steps 5 to 7).
2. The daily opus review: only what had none before its merge: the parser's
   (inline-places-parser to cells-without-leading-pipe), align-older-losses,
   file-named-dash, follow-hit-in-stdin, marks-after-reopen.
3. The ready list, in its order.
4. Weekly stress: next due 2026-12-30.
5. A change to the view or the history is reviewed **before** its merge,
   with random sequences compared with `main`: each has found something.

## Waiting on Andreas

* **Demos, when he has time:** code 3 and git 2
  (`untracked/demos-2026-12-11.md`), code 6
  (`untracked/demos-2026-12-14.md`), ext 3
  (`untracked/demos-2026-12-16.md`). The ext 3 findings of 12-15 (the
  selection lost after `user.send_panes`; two blank lines before
  `path:line`) still want his call.
* **Decided 2026-12-24:** P108, `n` after `?` and Enter on an empty `/` line as
  `less` and vim do (search-repeats-as-less). Where he has not said otherwise,
  `less` and vim behaviour is what he wants.
* **Decided 2026-12-23:** P104 (`-` on a terminal is an error), P105 (a step
  in a list is an entry), P106 (Escape does not open a closed file again;
  the orchestrator's judgement at his request). All done the same evening.
* **Before the first publish:** he has logged in to crates.io and made the token
  (steps 2 and 3 of `docs/releasing.md`, 2026-12-24). It was to last a week, so
  publish by 12-30 or he makes a new one. Left: a green CI run on the commit;
  then he runs the loop (step 4) himself.
* **Decided by the orchestrator, reported to him:** a closed standard input
  opens again with all that has arrived; `-` is standard input everywhere and
  `./-` the file; an image's alt text is in its `children` (`doc.blocks`); in
  lists the wheel steps entries as `j` does, and an entry taller than the
  screen is scrolled through first; commands of one request behave as sent one
  at a time (`docs/command-api.md`); P107.

## How to verify on this machine (the incus container)

* Run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`,
  with `TMPDIR=/var/tmp` in front. The container already has only those
  CPUs; the prefix stays, for the host's faulty CPUs 8 and 9. Brief agents
  the same.
* Andreas's `pathlamp` runs `~/devel/pathlamp/target/release/pathlamp`, the
  same path on the host: rebuild it here after merges.
* At most two story worktrees, in `../pathlamp-wt/`; keep 60 GB free. A
  worktree's `target/` grows to 70-110 GB; `main`'s `target/debug` (50 GB
  after a full run) may be deleted when the disk is low.
* Agents never run `cargo xtask ci`, `red`, `stress` or `cargo mutants`;
  the orchestrator runs `ci --affected` and `red` per story, the full suite
  before a push.
* Split roles for every story with behaviour (P100). The orchestrator may
  fix a test's premise or hygiene, noted in the story. Agents sometimes delete tracked `.proptest-regressions` files and
  put them back: check `git status` before merging.
* Merge `main` into a story branch, never rebase; explicit paths. After
  editing `ci.yml`, run `cargo test -p xtask --test workflow`.
* Pushing: `git push origin main` over ssh (`github-private`); the key has
  no passphrase now, no `ssh-add` needed. `gh auth status` shows only
  `andreaskalin`; check it before every `gh` call.
* A killed `xtask red` leaves wrong builds: remove its checkout
  (`target/xtask-red`) and `target/debug/.fingerprint/pathlamp-*`.
* `xtask red` never beside an implementer in the same worktree: tests that
  run the real binary may get the fixed one. Two full builds at once can
  fill the disk (14 GB left on 12-23).
* Agents share the session's scratchpad: give each its own subdirectory in
  the brief (two overwrote each other's script on 12-23).
* Kill by PID only; never SIGSTOP a background job's top process; no
  stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  `python3 plan/check.py .`, each milestone's `notes.md`. Decisions:
  `docs/decisions.md` (next P110). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
