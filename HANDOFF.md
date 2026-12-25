# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-25, evening. **pathlamp 0.1.1 is on crates.io** (tag `v0.1.1` on `4d478d0d`),
the first publish by GitHub. `main` has version 0.1.1 and all of the day but the two below.
Full CI on `main` (run 51809613940): look at `macos`, `linux-musl` and `linux-no-tree-sitter`;
the rest was green.

**To do for 0.2.0, in this order** (P111, P113; Andreas says when to publish):

1. **Branch `config-file`** (windows-config-file, 369417a5): finished, red, right on Windows (run
   51811005835), criteria ticked in its file. Left: `main` merged in, full `ci`, merge, tick.
2. **windows-no-file-hyperlinks** (2, security, P115): not begun. `main` has the hole. The branch
   `file-links` and its worktree wait for after 0.2.0 (P115; the review is in the story
   windows-file-links); remove the worktree, keep the branch.
3. **windows-viewer-tried** (2): the READMEs (both), `docs/architecture.md` (platform table) and
   `docs/terminal-setup.md` still say that there is no viewer on Windows; the test of `CSI c`.
4. **A Windows binary for Andreas** (`untracked/tools/ci-probe/build.yml`, branch
   `ci-windows-binary`) to `untracked/windows/`, and his guide
   `untracked/demos-2026-12-25-windows.md` brought up to date: the warning and the
   `PATHLAMP_CONFIG` steps go, `%APPDATA%\pathlamp\config.toml` comes in. The binary there now
   has the hole that windows-no-uninvited-contact closed: he waits for the new one.
5. Full CI on GitHub green (three more of five for long-line-budgets-on-runners), his word.

Release notes of 0.2.0: bookmarks and search history of 0.1.x on Windows are not found again; a
configuration under `HOME\.config` there moves to `%APPDATA%\pathlamp`; more file types are
refused by `user.open_with` there; the fault in 0.1.0 that windows-open-runs-nothing mended.

**0.4** (P116): language servers and Emacs's `TAGS`.

**Windows and Macs:** tests that need them come from temporary branches on GitHub with one small
workflow: `untracked/tools/ci-probe` (probe2.sh pushes, probe-wait2.sh reads; `example-*.yml`,
one of them runs Apple's Terminal and takes pictures: macOS 15 only, `--background dark`).

Per story: writer, `xtask red`, implementer, diff read, opus review for the view or the
history, `main` merged in, `red` and full `ci`, merge, "Verified" paragraph, push.

## Now

* **Phase 5 (0.3): every story done;** four milestones wait for demos.
* **Ready to do, release 2:** search-finds-empty-lines, test-program-died-on-macos (the first
  criterion), copy-refused-in-vte, daily-ci-only-after-a-change, ci-mac-lint, links-to-a-pipe, blank-past-column-65535,
  code-span-places-crlf, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor, blank-last-line-after-reload,
  heading-letter-over-reload, prompt-over-several-reloads, long-line-reload-cost, fmt-in-parts.
* **Waiting for CI runs:** long-line-budgets-on-runners (five in a row, from the first run on
  `main` after 2026-12-25); tags-hostile-on-runners (five in a row, from run 51637303209);
  stdin-pipe-test-macos (one on an arm64 Mac).
* **⚠️ Andreas:** "Trusted Publishing Only" on each crate (`docs/releasing.md`, step 7).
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
  to 31 GB on 12-24, and a full `ci` beside a stress run filled it on 12-25, which stops the
  host too: one full build at a time, and never beside a stress run.
* `python3 untracked/tools/prune.py <worktree>` deletes superseded test programs
  (20 to 50 GB each time): between a red check and the suite, never during a stress run
  (it took a program from one on 12-25).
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
  `docs/decisions.md` (next P117). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
