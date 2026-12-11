# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-11.

## Now

* Merged 2026-12-11 (journal): git 2 show-highlighting; release 2
  callers-list-stable, show-readable-date, results-no-underline,
  follow-in-status, keys-feed-property-root, outline-of-open-document,
  paste-into-prompt. `main` not pushed yet this session.
* code 3 and git 2 have no open story: each waits only for its demo.

## Next (no answer from Andreas needed)

1. release 2, the follow-ups of 2026-12-11's reviews:
   results-back-in-history and definition-later-answer-shown (2 each,
   sonnet; both touch `sym.rs`, one after the other),
   paste-search-budget (2, sonnet), paste-too-long-said (2, opus,
   split roles).
2. release 2, from Andreas's report of 2026-12-09: record-selection (5,
   opus, split roles; its contract rows `view.column`, `sel.start`,
   `view.record` written first); keys-feed-nested (3, opus);
   panic-hook-socket (2, opus); session-name-unicode (2) and
   socket-lock-file (3, opus; contract rows first).
3. ext 3 in order: session-title (3, split roles), send-panes-zellij
   (5, split roles), send-panes-tmux (3, split roles); contract rows
   in ext 3's notes, written before each dispatch.

**Disk:** a worktree running ci, red and long property tests reaches
100-160 GB. At most two story worktrees at once; agents never run
`cargo xtask red`. Mutants: `--timeout 600` if the baseline looks
short. `TaskStop` an agent after its report: many leave work running.

## Waiting on Andreas

* **Demos:** `untracked/demos-2026-12-11.md`: code 3 (callers, the
  same list four times), git 2 (syntax colours and readable dates in
  `git.show`), results-no-underline, follow-in-status,
  outline-of-open-document; each closes its milestone or checks a
  story. And 5c of 2026-12-10 (send to a kitty window; corrected:
  `user.send_pane tool=kitty pane=id:N`), at a local kitty on the
  shed computer, plain kitty windows, not over et or in zellij.
  Demos as he asked: literal ordered steps, what happens and why,
  fenced code, `--session demo` everywhere.
* **Confirm** paste-into-prompt: a pasted tab is removed, not a space.
* **Open question:** the keys-feed-sequence property no longer feeds
  `sym.*` keys (they race the index); get that coverage back (a wait
  for the index between keys), or leave it?
* **CI minutes** (GitLab, 77 of 400 left on 2026-12-10): push with
  `git push -o ci.skip origin main`; a pipeline is run on purpose,
  about weekly and before a release. `glab`'s token has expired.
* **Open question**: `--wait` does not wait for the symbol index (a
  first `sym.callers` after `serve` is `complete:false`,
  `waiting_for:["index"]`); as documented, or to change?
* **Confirm**: a tag character copies as U+FFFD. **Open**: ignored
  entries dim? **Windows** (a VM).
* **The project's name**: shortlist pathlamp, linewalk,
  filelantern/textlantern; ghostwalk leaned to on 2026-11-14. Blocks
  the rename, publishing, release builds and packages.
* **Release builds' 11 questions**; macOS and Windows testing (term
  5); accounts (crates.io, AUR, Homebrew); bookmark keys (P87), the
  finder's several matches.

## Known, not yet a story

* `crates/codeless/tests/serve.rs`
  `sigterm_ends_the_server_whose_socket_file_was_replaced_and_leaves_the_replacement`
  failed once under load (2026-12-07). A second failure: a bug story.
* `crates/codeless-tui/tests/git_marks.rs`
  `after_a_reload_the_old_revision_s_marks_are_never_drawn` failed once
  under two mutants runs (2026-12-08), passed alone. A second failure:
  a bug story.
* macOS, unconfirmed: notify's kqueue may miss an in-place write.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* Disk: keep 60 GB free (`df -h /` before each heavy step); an idle
  `target/`, and `target/debug/incremental` where no `rustc` runs, may
  be deleted. One heavy check per worktree, `cargo xtask red` last and
  alone; never two stress or mutants runs, never a shared
  `CARGO_TARGET_DIR`. A test failing under load is rerun once; failing
  again, it gets a release 2 bug story.
* **Temp directories in tests:** a test holds a `tempfile::TempDir`
  (convention and lessons in release 2's notes, "Temp directories in
  tests"); `cargo xtask ci` runs its test step in a private
  `/tmp/xt-XXXXXXXX`, fails on anything left, and its `temp-grep` step
  rejects `temp_dir()` and `/tmp` in test files.
* A binary test starts codeless through `crates/codeless/tests/common`
  (`codeless()`), never a bare `Command`.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`; a new command joins the shipped lists (`run.rs`,
  `commands.rs`, `discover.rs`, both `user_commands.rs`,
  `xtask/tests/docs.rs`). Explicit paths, never `git commit -a`; some
  `proptest-regressions` folders are tracked.
* An agent whose permission check refuses an edit stops and reports;
  the orchestrator asks Andreas, never edits in its place.
* Stop an agent before checking its worktree (`TaskStop`) and check
  with `ps` that nothing of its runs; kill by PID only, never `pkill -f`.
* cargo-mutants: the run script of 2026-12-09 is kept beside the demo
  files (`--in-diff` of the milestone's lines still at HEAD,
  `--test-package <crate> --test-package codeless`, the mutants
  lock). No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P93). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
