# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-12-12, evening.

## First thing on 2026-12-13: the rename and the move to GitHub

**Remind Andreas of this section first, as he asked (2026-12-12).**

* **Decided (P93, `docs/decisions.md`):** move to GitHub, his private
  account `andreaskalin`, no mirror, with the rename (URLs change
  once). Never `andreaskalin-rs` (only `~/win/git`).
* **The name:** he named the repository `pathlamp`; confirm in the
  morning (he felt ghostwalk was better, "kill your darlings"). Ask
  whether the environment variables and the config directory take the
  full name or a short prefix.
* **Repository (empty):** `git@github.com:andreaskalin/pathlamp.git`. Before
  any push or `gh` use, Andreas: `! gh auth login` as `andreaskalin`
  (on 2026-12-12 `gh` had only `andreaskalin-rs`, active), `! gh auth
  switch -u andreaskalin`, and `! ssh -T git@github.com` must greet
  `andreaskalin`. Then set the topics (`gh repo edit … --add-topic`,
  or the gear beside About): terminal, tui, pager, markdown,
  markdown-viewer, code-viewer, rust, cli, ai-agents, agentic-coding.
* **The rename touches:** 23 `codeless-*` crates, `CODELESS_*` env vars,
  `~/.config/codeless`, the cache and runtime directories, the socket
  path, xtask's CI volume names, README and CLAUDE.md (the tagline is
  a pun on `less`), docs, the local folder and the worktree folder.
  The move: `.gitlab-ci.yml` becomes a workflow (Linux, macOS, Windows,
  arm64), release-pipeline and crate-publish follow. Plan it as
  stories first; no branch is open now.

## Now

* Merged 2026-12-12 (journal), seventeen stories, nothing in flight,
  no worktree. `main` is local since ff23e222 (GitLab, 2026-12-11).
* **socket-lock-file** is merged but not ticked: AC1's macOS half is
  proved only by CI's macOS job (after the move).

## Next (no answer from Andreas needed)

1. The rename and the move, once he has answered (above).
2. release 2, after the rename: github-move (5, drafted; open: what
   `cargo xtask ci-container` becomes, it reads `.gitlab-ci.yml`),
   build-disk-size (2), parallel-test-binaries (3: the suite's 7
   minutes run one executable at a time), panic-message-sanitised (3,
   split roles), lock-file-edges (3).
3. ext 3 in order: session-title (3, split roles), send-panes-zellij
   (5, split roles), send-panes-tmux (3, split roles); contract rows
   in ext 3's notes, written before each dispatch.

## Waiting on Andreas

* **The name** and the GitHub repository (above).
* **Defaults taken 2026-12-12, to reverse if he wants:** a selection
  in the record view is values only, one per line (labels would need
  multi-range selections); `j` after a drag in the record steps a row;
  the budget of one key in `/` is 50 ms release, 400 ms debug
  (`crates/codeless-tui/tests/search_keystroke_budget.rs`); a record
  with no values refuses the column cursor (error 1002, kind
  `view.no_value`; built, record-cursor-empty-row);
  record-view-scroll's keys go to him in its plan.
* **Demos:** `untracked/demos-2026-12-12.md` (today's: the record
  view, keys.feed, speed, split paste, lock file; the drag not tried
  headless), `untracked/demos-2026-12-11.md` (code 3 and git 2 wait
  only for theirs), 5c of 2026-12-10 (kitty send).
* **Open:** keys-feed-sequence's property no longer feeds `sym.*`
  keys (they race the index); get that back, or leave it?
* **Open:** `--wait` does not wait for the symbol index (a first
  `sym.callers` after `serve` is `complete:false`); as documented, or
  change?
* **Confirm:** a pasted tab is removed, not a space (paste-into-prompt);
  tag character copies as U+FFFD. Ignored dim? Windows VM.
* **Release builds' 11 questions**; macOS and Windows testing (term
  5, now by GitHub runners); accounts (crates.io, AUR, Homebrew);
  bookmark keys (P87), the finder's several matches.

## Known, not yet a story

* Four, in release 2's notes ("Known, not yet a story"): a second
  failure of any of them is a bug story.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* At most two story worktrees (each `target/` reaches 100-160 GB);
  agents never run `cargo xtask red`; stress pins CPU 0 for about
  2.5 hours, so the rest runs on `taskset -c 1-7,10-31` meanwhile.
* Disk: keep 60 GB free (`df -h /` before each heavy step). One heavy
  check per worktree, `cargo xtask red` last; never two stress or
  mutants runs, never a shared `CARGO_TARGET_DIR`. A test failing
  under load is rerun once; failing again, it gets a release 2 bug
  story. `cargo xtask red` runs debug builds: a budget test must be
  red there too.
* Agents log inside their worktree's `target/`, never fixed names in a
  shared directory; a wait loop uses `pgrep -f "^target/debug/xtask"`.
* Tests hold a `tempfile::TempDir` (ci rejects `/tmp`, leftovers); a
  binary test starts codeless through `crates/codeless/tests/common`.
* Merge `main` into a story branch, never rebase; a changed command
  runs `xtask docs`; a new command joins the shipped lists (`run.rs`,
  `commands.rs`, `discover.rs`, both `user_commands.rs`,
  `xtask/tests/docs.rs`). Explicit paths, never `git commit -a`.
* An agent refused an edit stops and reports. `TaskStop` an agent
  after its report; kill by PID only.
* No stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P94). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
