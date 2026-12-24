# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-24, morning, before a restart of the session. 38 stories merged
and pushed since the morning of 12-23 (journal). **Two branches under way** in
`../pathlamp-wt/`; the restart ended their agents, tests and reviews:

* **column-kept** (command-prompt-keeps-column, cursor-mode-end-told). Its red
  check and full suite passed at 9d0f3fb7. The review then found three things;
  88826df6 is the red commit for them, the fixes were being written: a `:`
  opened over an open `/` after another document was shown must take the place
  shown (`prompt/origin.rs`: `place_shown` when the search has no origin
  there, and tell no offset for a place not shown); the record view then comes
  from `search.took.record`; `v` begins on a mark that begins on the screen,
  else on the cursor row's first place. Look at the uncommitted files first.
* **typed-and-reloaded-place** (typed-place-after-resize, 4 points now, and
  reload-character-above-top). Implemented and read; its red check, full suite
  and opus review (realistic edits against `re_anchor`) had no result yet: run
  all three again. `main` has other plan totals: take its and add 2 points.

Per story: test writer (sonnet), `xtask red`, implementer, diff read, opus
review for the view or the history, `main` merged in, `xtask red` and full
`xtask ci`, merge, tick with a "Verified" paragraph, push, worktree removed,
release binary rebuilt.

## Now

* **Phase 5 (0.3): every story done;** four milestones wait for demos.
* **Ready to do, release 2:** search-repeats-as-less (after column-kept). To
  file: a cursor on a markdown heading's first letter goes to the hidden `##`
  at any reload (older, found by reload-character-above-top; 1 point).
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
   of its alt text), file-named-dash, stale-mark-after-reload, and the
   evening's: follow-hit-in-stdin, escape-after-origin-closed,
   and the parser's five (inline-places-parser to places-after-multiline-link).
   Reviewed already: list-cursor-by-entry, format-and-abort-place.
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
* **Decided 2026-12-24:** P108, `n` after `?` and Enter on an empty `/` line as
  `less` and vim do (search-repeats-as-less). Where he has not said otherwise,
  `less` and vim behaviour is what he wants.
* **Decided 2026-12-23:** P104 (`-` on a terminal is an error), P105 (a step
  in a list is an entry), P106 (Escape does not open a closed file again;
  the orchestrator's judgement at his request). All done the same evening.
* **Before the first publish** (he decides then, "soon"; holidays now): README "made with AI"; copyright holder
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
  * **2026-12-23, lists:** the mouse wheel steps entries as `j` does; an
    entry taller than the screen is scrolled through first; with the column
    cursor on `j` stays by row.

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
  `docs/decisions.md` (next P109). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`.
