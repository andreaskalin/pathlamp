# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-24, evening. **pathlamp 0.1.0 is on crates.io** (23 crates, tag
`v0.1.0` on `b2bce82d`).

**Under way** (three worktrees; watch the disk, 60 GB free at least):

1. **`../pathlamp-wt/chopped-marks`** (marks-of-a-chopped-long-line): red checked, the
   implementer works. Merged before keys-never-wait: both touch the search in core.
2. **`../pathlamp-wt/keys-never-wait`** (keys-never-wait-for-a-search): red checked, open
   points settled in the story, the implementer works. Stress before the merge.
3. **The publish rehearsal is held:** Andreas said yes (2026-12-24) to push the tag
   `v0.1.0-rehearsal` on `741926c9` once CI run 51648576904 had passed `linux-musl` and
   `macos`, and to delete it afterwards. `macos` failed (long-line-budgets-on-runners: a
   bound; mend it first, then a new run and his yes for the new commit). Expected of the rehearsal:
   a token exchanged in the job `publish`, then a stop at "already exists". No other `v*`
   tag without his word.

**The Windows viewer** (P113, for 0.2.0): `../pathlamp-wt/windows-console` has four
stories (console-modes, console-input, caps, viewer), merged together. All its Windows
tests pass on GitHub (run 51664852409, commit 051c28e5). The implementer is on the second
part (`render` in an old console, the title, docs). Andreas has the install command for
the branch `windows-viewer` and tries it when he has time; his verdict is the checkpoint.
Windows tests run on the temporary branch `ci-windows-console` (HEAD with only a probe
workflow, about a minute; delete both branches afterwards). Then windows-plain-paths and
windows-viewer-tried. yanked-crates-fail (1) is before 0.2.0 too.

**Before 0.2.0 is published** (P111; Andreas says when): marks-of-a-chopped-long-line (3), keys-never-wait-for-a-search (8; design in
search-does-not-freeze.md). vte-terminals is merged, its try in
Ptyxis is left. No 0.1.1 is planned.

Per story: test writer (sonnet), `xtask red`, implementer, diff read, opus
review for the view or the history, `main` merged in, `xtask red` and full
`xtask ci`, merge, tick with a "Verified" paragraph, push, worktree removed,
release binary rebuilt.

## Now

* **Phase 5 (0.3): every story done;** four milestones wait for demos.
* **Ready to do, release 2:** the two above, search-finds-empty-lines, test-program-died-on-macos (the first
  criterion), copy-refused-in-vte, narrow-quoted-code-cell, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor, blank-last-line-after-reload,
  heading-letter-over-reload, prompt-over-several-reloads,
  long-line-reload-cost, fmt-in-parts.
* **Waiting for CI runs:** tags-hostile-on-runners (five in a row, from run 51637303209);
  stdin-pipe-test-macos (one on an arm64 Mac).
* **Waiting for Andreas ("later"):** release 2's windows-opener,
  windows-open-executables, record-view-scroll, release-builds,
  release-pipeline, packages; release 3 user-guide-install.

## Next

1. The above; long-line-budgets-on-runners; the Windows stories from the first free worktree.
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
  `docs/decisions.md` (next P114). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
