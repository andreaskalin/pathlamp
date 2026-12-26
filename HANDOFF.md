# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-26, afternoon. **pathlamp 0.2.0 is on crates.io** (tag `v0.2.0`, `936a5e9e`). `main` is
far ahead of it: the journal of 12-26 has what. The full `ci` passed on `main` at `d734617f`. The branch
`file-links` is old and stays unmerged (windows-file-links waits for Andreas, P115).

**Two sessions work here.** The other one has 0.4; its state is in
`plan/markdown/milestone-6-diagrams-maths-images/notes.md` (its name may change: see `ListAgents`):
the worktree `../pathlamp-wt/mermaid`, and `pathlamp-draw`, merged. Agreed with it: one full build
(`ci` or `red`) at a time, asked for by message; it pushes nothing, `main` is pushed after our `ci`;
who edits `plan/README.md` says so. **It waits to be told when table-padding-cost is in `main`**, and
when callers-list-fills-itself is (it wants `reload.rs`).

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
  * `less-links` (less-follows-links, with `send-picks-the-pane` merged into it): both done and reviewed, diffs
    read, `main` merged in. Left for both: `red` one by one in `red-callers` (of send: `4e6391ae`, `ffb9247a`,
    `9fa9871a`, `05f3f07f`, `0612b79a`, the earlier 8 are proven; of less: all 9), one full `ci` in
    `less-links`, then merge `send-picks-the-pane` first, `less-follows-links` second, tick both, demos.
  * `send-pane` (send-picks-the-pane): nothing more to do there.
  * `prompt-sel` (prompt-keeps-the-selection): on top of `send-picks-the-pane`; a sonnet test writer is at
    work. Then an implementer, opus review, and so on.
  * `red-callers`: a detached worktree for red checks, `red_each.py`; delete it when that is merged.
* **Ready to do, release 5:** prompt-keeps-the-selection, then send-key (P119; both after send-picks-the-pane), less-follows-links (P121; demo it),
  large-tables-open (an ordinary CSV of 5 MB holds the viewer 7 s), rust-version-is-true (1.92),
  empty-task-then-definition, prompt-open-says-its-words, long-list-measured, two-letter-hint-cut, test-program-died-on-macos (the first
  criterion), copy-refused-in-vte, daily-ci-only-after-a-change, links-to-a-pipe, blank-past-column-65535 (probably mended by wrap-off-in-results: test it),
  code-span-places-crlf, back-to-the-row-in-a-changed-file,
  lower-screen-keeps-cursor, blank-last-line-after-reload,
  heading-letter-over-reload, prompt-over-several-reloads, long-line-reload-cost, fmt-in-parts, click-keeps-the-view,
  undrawn-match-in-a-tall-row, csv-breaks-and-quotes, empty-list-asks-its-project, history-pane-current-line, command-line-history-kept, tmux-buffer-left-behind, tab-selects-what-is-seen,
  filter-key-in-vi (last). continued-without-a-stop and panic-in-a-frame only after 0.4's
  branch picture-output is merged.
* **Release nothing from `main`, and do not rebuild `target/release/pathlamp`** (Andreas runs it, in kitty),
  until picture-output is merged: Ctrl-Z right after a resize can type a terminal's answer at the shell.
* **Waiting for CI runs:** long-line-budgets-on-runners (five in a row, from the first run on
  `main` after 2026-12-25); tags-hostile-on-runners (five in a row, from run 51637303209);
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
* **Disk:** a `ci` or `red` of a viewer story grows a `target/` to 170-220 GB. Start one only with 120 GB
  free, one at a time, never beside a stress run; keep 60 GB free; delete a worktree when it is
  merged. `main`'s `target/debug` may be deleted. A red check beside an implementer: in a worktree
  of its own, on fixed commits.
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
  `docs/decisions.md` (next P120). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
