# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-25, 06:15 UTC. **pathlamp 0.1.0 is on crates.io** (23 crates, tag
`v0.1.0` on `b2bce82d`). Merged since: the search stories but one, Ptyxis, the
**viewer on Windows**.

**Under way:**

1. **`../pathlamp-wt/keys-never-wait`** (keys-never-wait-for-a-search): implemented,
   reviewed, the five findings mended and read, `main` merged in. Left, in daytime:
   `xtask red`, full `ci`, **stress**, merge.
2. **`../pathlamp-wt/narrow-code`** (narrow-quoted-code-cell): fixed, read, `main` merged
   in. Left: `xtask red`, full `ci`, merge. For both, `red` and `ci` start by themselves at
   08:30 UTC on 12-25 (`untracked/tools/ci-probe/morning.sh`); see `ps`, and the results in
   `/tmp/claude-1000/s/560422339438/scratchpad/{narrow-code,keys-never-wait}-{red,ci}.log`,
   with `done-narrow` and `done-keys` beside them at the end. Lost: run them again.
3. **The publish rehearsal is held:** Andreas's yes (2026-12-24) was for the tag
   `v0.1.0-rehearsal` on `741926c9` after its CI run; the Intel Mac failed there on a time
   limit. Mend long-line-budgets-on-runners (a bound in times a reference), run CI on `main`,
   then ask him for the new commit. Expected: a token exchanged in the job `publish`, then
   a stop at "already exists"; delete the tag afterwards. No other `v*` tag without his word.

**Before 0.2.0 is published** (P111, P113; Andreas says when): the two above,
long-line-budgets-on-runners, yanked-crates-fail (branch of that name, waits for `ci`),
and on Windows: windows-open-runs-nothing (3, security, first), windows-programs-found (3),
windows-plain-paths (2), windows-ctrl-break (2), windows-ctrl-c-in-a-program (2),
windows-file-links (2), windows-viewer-tried (2: docs, README, his findings).

**Windows (P113):** Andreas tried the viewer on Windows 11 on 2026-12-25, all right: it
goes into 0.2.0. Windows-only
tests, a Mac's terminal tests and a Windows binary come from temporary branches on GitHub
with one small workflow: `untracked/tools/ci-probe` (probe2.sh pushes, probe-wait2.sh reads).

Per story: writer, `xtask red`, implementer, diff read, opus review for the view or the
history, `main` merged in, `red` and full `ci`, merge, "Verified" paragraph, push.

## Now

* **Phase 5 (0.3): every story done;** four milestones wait for demos.
* **Ready to do, release 2:** search-finds-empty-lines, test-program-died-on-macos (the first
  criterion), copy-refused-in-vte, blank-past-column-65535,
  code-span-places-crlf, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor, blank-last-line-after-reload,
  heading-letter-over-reload, prompt-over-several-reloads, long-line-reload-cost, fmt-in-parts.
* **Waiting for CI runs:** tags-hostile-on-runners (five in a row, from run 51637303209);
  stdin-pipe-test-macos (one on an arm64 Mac).
* **Waiting for Andreas ("later"):** release 2's windows-open-executables (only the case
  with a rule is left), record-view-scroll, release-builds,
  release-pipeline, packages; release 3 user-guide-install; the try in Ptyxis.

## Next

1. The above, in that order.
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
  after a full run) may be deleted when the disk is low. Three builds at once took the disk
  to 31 GB on 12-24: run prune.py in a loop beside a long `red`.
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
