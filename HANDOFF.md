# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-25, night. **pathlamp 0.1.1 is on crates.io** (tag `v0.1.1` on `4d478d0d`),
the first publish by GitHub. `main` has version 0.1.1 and all of the day; no story branch is
open but `file-links` (kept for after 0.2.0; the review is in windows-file-links).
Full CI on `main` at 108d807a: **run 51825672900, started 2026-12-25 evening: read it first.**
The run before it (51820243225) was green on every Linux job that ended, and red on `windows`:
a hang in `notify` 8.2.0, mended by 8.2.2 (notify-closed-handle).

**To do for 0.2.0** (P111, P113; Andreas says when to publish):

1. That run green: `linux-musl` (mended by musl-two-slashes, seen here only for its test),
   `windows` (several new test files), `macos` (hours; `macos-arm64` often gets no machine).
2. ⚠️ **Andreas tries the Windows binary** (`untracked/windows/pathlamp.exe`, 108d807a) by
   `untracked/demos-2026-12-25-windows.md`: copying and dragging, an editor and back. It is the
   last criterion of **windows-viewer-tried**; what he finds is mended or filed.
3. His word, then `docs/releasing.md`.

A newer cargo warned of the manifests' `homepage`: gone from `main`; `release-0.1.1` still warns.

Release notes of 0.2.0: bookmarks and search history of 0.1.x on Windows are not found again; a
configuration under `HOME\.config` there moves to `%APPDATA%\pathlamp`; more file types are
refused by `user.open_with` there, and a link or a short name to one; links to files are no
longer the terminal's there (P115); the fault in 0.1.0 that windows-open-runs-nothing mended.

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
* **Asked 2026-12-25, before 0.2.0:** `E` for `user.open_editor` in every shipped profile? It has
  no key, so the help does not show it (he looked). Free in all three; recommended: yes.
* **Asked when it suits:** codegraph on Windows (question 15 of code 3's notes): its risk is
  gone since windows-cmd-finds-its-own.

## How to verify on this machine (the incus container)

* Run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`,
  with `TMPDIR=/var/tmp` in front. The prefix keeps
  off the host's faulty CPUs 8 and 9. Brief agents the same.
* Andreas's `pathlamp` runs `~/devel/pathlamp/target/release/pathlamp`, the
  same path on the host: rebuild it here after merges.
* At most two story worktrees, in `../pathlamp-wt/`; keep 60 GB free. A
  worktree's `target/` grows to 70-110 GB; `main`'s `target/debug` (50 GB
  after a full run) may be deleted when the disk is low. A full `ci` beside a stress run filled it on 12-25, which stops the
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
* `xtask red` never beside an implementer in the same worktree: tests that
  run the real binary may get the fixed one.
* Agents share the session's scratchpad: give each its own subdirectory.
* Kill by PID only; never SIGSTOP a background job's top process; no
  stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  `python3 plan/check.py .`, each milestone's `notes.md`. Decisions:
  `docs/decisions.md` (next P117). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
