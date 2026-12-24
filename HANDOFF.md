# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-24, evening. **pathlamp 0.1.0 is on crates.io** (23 crates, tag
`v0.1.0` on `b2bce82d`).

**Three things under way at the end of the session** (it was cleared; agents, tests
and watches may have ended with it):

1. **`../pathlamp-wt/search-shown`** (search-only-what-is-shown): implemented, diff read,
   one wrong number in a test corrected, `main` merged in. Red check and full suite
   were running (`ss-red.log`, `ss-ci.log` in the session's scratchpad). If their
   result is lost: `xtask red main..search-shown`, `xtask ci`, then
   `untracked/review-probes-2026-12-24/finish.sh search-shown <verified text>
   search-only-what-is-shown`.
2. **`../pathlamp-wt/vte`** (vte-terminals, for Ptyxis): the test writer (sonnet) was at
   work; see `git log main..vte`. Then settle, implementer (opus), checks, merge.
3. **The publish rehearsal: Andreas said yes (2026-12-24)** to push the tag
   `v0.1.0-rehearsal` on `741926c9` once CI run 51648576904 has passed `linux-musl` and
   `macos` (the Intel one, required), and to delete the tag afterwards. Expected: all
   checks, a token exchanged in the job `publish`, then a stop at "already exists".
   Then "Trusted Publishing Only" may be offered. No other `v*` tag without his word.

**Before 0.2.0 is published** (P111; Andreas says when): search-only-what-is-shown
(above), marks-of-a-chopped-long-line (3), keys-never-wait-for-a-search (8; design in
search-does-not-freeze.md). vte-terminals goes into it too. No 0.1.1 is planned.

Per story: test writer (sonnet), `xtask red`, implementer, diff read, opus
review for the view or the history, `main` merged in, `xtask red` and full
`xtask ci`, merge, tick with a "Verified" paragraph, push, worktree removed,
release binary rebuilt.

## Now

* **Phase 5 (0.3): every story done;** four milestones wait for demos.
* **Ready to do, release 2:** the two above, search-finds-empty-lines, test-program-died-on-macos (the first
  criterion), vte-terminals (Ptyxis), narrow-quoted-code-cell, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor, blank-last-line-after-reload,
  heading-letter-over-reload, prompt-over-several-reloads,
  long-line-reload-cost, fmt-in-parts.
* **Waiting for CI runs (no work):** long-line-budgets-on-runners and
  tags-hostile-on-runners (five in a row): count from run 51637303209 (2026-12-24).
* **crate-publish:** all set up, both tokens revoked; left is a tag run (above).
* **stdin-pipe-test-macos:** ticked when CI passes it on an arm64 Mac.
* **Waiting for Andreas ("later"):** release 2's windows-opener,
  windows-open-executables, record-view-scroll, release-builds,
  release-pipeline, packages; release 3 user-guide-install.

## Next

1. The three things above, then the search stories.
2. The daily opus review: only what had none before its merge: the parser's
   (inline-places-parser to cells-without-leading-pipe), align-older-losses,
   file-named-dash, follow-hit-in-stdin, marks-after-reopen,
   changed-line-with-new-number, search-matching-linear,
   search-only-what-is-shown.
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
* Where he has not said otherwise, `less` and vim behaviour is what he wants.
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
* `python3 untracked/tools/prune.py <worktree>` deletes superseded test programs
  (20 to 50 GB each time): between a red check and the suite.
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
  `docs/decisions.md` (next P113). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
