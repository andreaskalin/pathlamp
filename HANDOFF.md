# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-23, end of the second day in the incus container. Twelve
stories merged and pushed today (journal), the last push after a full suite
(744 of 744). No story is under way, there is no story worktree or branch.

## Now

* **Phase 5 (0.3): every story done;** four milestones wait for demos.
* **Ready to do, release 2, one at a time where they share code.** First
  **inline-markup-quadratic** (a long line of markup freezes the viewer:
  8 s for 100 kB in a table cell) and follow-hit-in-stdin (Enter on a hit
  in piped input is an error). Then inline-places-parser (after the first),
  goto-open-generated, run-batch-reads-dash, table-bars-ambiguous-wide; in
  the view typed-place-after-resize, search-place-mode-off,
  format-and-abort-place, reload-character-above-top,
  toc-blank-after-dir-pane, heading-step-at-last-line, reload-then-command,
  reopen-in-one-request-stale.
* **Waiting for CI runs (no work):** long-line-budgets-on-runners (3 of 5
  runs in a row), tags-hostile-on-runners (0 of 5). The runs of 12-22 and
  12-23 are not counted: GitHub gave no macOS machine (last run 12-21).
* **crate-publish: Andreas wants 0.1.0 on crates.io** (2026-12-21). First
  his answers on the copyright holder and the README (below), then his
  go-ahead and token: a published version cannot be taken back.
* **Waiting for Andreas ("later"):** release 2's windows-opener,
  windows-open-executables, record-view-scroll, release-builds,
  release-pipeline, packages; release 3 user-guide-install.
  Term 5's stories are all done; the milestone is not ticked.

## Next

1. Tomorrow's scheduled CI run, the first with most of today's merges. No
   macOS machine a third day: try another runner type for that job.
2. The daily opus review: align-older-losses (an image is now a container
   of its alt text), file-named-dash, stale-mark-after-reload.
3. The ready list, in its order.
4. Weekly stress: done 2026-12-23, 10 of 10; next due 2026-12-30.
5. A change to the view or the history is reviewed **before** its merge,
   with random sequences compared with `main`: each has found something.

## Waiting on Andreas

* **Demos, when he has time:** code 3 and git 2
  (`untracked/demos-2026-12-11.md`), code 6
  (`untracked/demos-2026-12-14.md`), ext 3
  (`untracked/demos-2026-12-16.md`). The ext 3 findings of 12-15 (the
  selection lost after `user.send_panes`; two blank lines before
  `path:line`) still want his call.
* **Escape may reopen a file a script closed** (review of
  history-closed-corners): at f5, open `:`, a script runs `doc.close f5`,
  Escape opens f5 again at its line. It follows P103 (a file keeps its
  entries), but a reader may not expect it back. Keep, or stay on the file
  shown?
* **`-` when standard input is the terminal** (stdin-is-the-terminal):
  opening it takes the viewer's keys. An error at once? The orchestrator
  recommends it; asked 12-23.
* **A list's cursor moves by screen row**, so in a results list whose
  entries wrap (long paths) `j` moves within an entry. Should lists move by
  entry (the orchestrator recommends it)? Not filed.
* **Before the first publish:** README "made with AI"; copyright holder
  (himself or Ctrlmeta AB).
* **Decided by the orchestrator 2026-12-22 and 23, to report:**
  * **Changed 2026-12-23** (stdin-read-on-loop): in the viewer and `serve`,
    a closed standard input opens again with all that has arrived, by
    `doc.open`, `nav.goto` and `mark.jump`; commands that only read a path
    are error 1001 when `-` is not open. Only `pathlamp run` still says
    "standard input was closed and cannot be read again".
  * With ambiguous characters wide (no option sets it yet), a code block 6
    or 7 cells wide is framed with the Ascii glyphs, as the wide ones leave
    no room for code (ambiguous-wide-rules).
  * **2026-12-23, the document model:** an image's alt text is in its
    `children` and its link's `title`; its own `text` is empty
    (`doc.blocks`). `-` is standard input everywhere, `./-` the file.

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
  `docs/decisions.md` (next P104). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
