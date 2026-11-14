# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-11-08.

## Now

* Nothing runs. `main` is clean. The worktrees `stress-main` and
  `verify-main` in `../codeless-wt/` are for checks; no story branch
  is open.
* `main` was pushed to `origin/main` (GitLab,
  `andreas.kalin/codeless`) on 2026-11-14. Only Andreas pushes: his
  key has a passphrase, and the GNOME agent cannot ask for it from a
  Claude Code session (`ssh-add` the key in a terminal first).
* v0.1 is complete. v0.2 (phase 4) has 11 open stories; v0.3 (phase 5)
  has 23 more. The last work, on 2026-11-04, merged release 2
  tree-sitter-segfault and wrap-long-lines, and ext 2's last two
  stories.
* Andreas reads with codeless every day; markless is dropped.

## Next, in order (no answer from Andreas needed)

1. Release 2 **reload-window-flaky** (1 pt): `reload.rs`'s
   three-rewrites test saw two events under high load.
2. Release 2 **windows-opener** (3 pts, P83): open files on Windows
   with `ShellExecuteW` so a name like `a&calc` cannot run a command.
   Its last criterion needs Andreas on Windows.
3. Milestone-end `cargo mutants` for markdown 5 and ext 2.
4. Phase 5: code 3, ext 3, ext 4, git 1, git 2. Their questions are
   answered (P82, all as recommended); adjust each against the code
   before its first dispatch, and make the contract changes the
   defaults imply.

## Waiting on Andreas

Each with where it lives. None blocks items 1–4 above.

* **Demos**: ext 1 (`plan/ext/milestone-1-external-commands.md`) and
  ext 2 (`plan/ext/milestone-2-editor-handoff.md`); all their stories
  are in. markdown 5 waits for its mutants (item 3), then its demo.
* **The project's name.** Shortlist: pathlamp, linewalk,
  filelantern/textlantern. Blocks release 2's rename story, and with
  it publishing, release builds, the pipeline and packages.
* **Release builds' 11 questions**, each with a recommended default:
  `plan/release/milestone-2-packaging/release-builds.md`.
* **How macOS and Windows are tested** (P71 (1), D3 in
  `docs/decisions.md`): GitLab for Open Source needs a namespace with
  only open-source projects, so likely a separate group. Blocks term
  5's macos, windows and windows-pipe stories.
* **Accounts** for crates.io (the private GitHub account, never
  `andreaskalin-rs`), the AUR and a Homebrew tap: release 2.
* **The review of the 2026-10-31 defaults** (P82: 34 + 8 questions
  of ext 2–4, code 3, git 1–2, kept outside git). Only if he wants to
  overturn one.
* **Small open choices**: the vi and emacs profiles bind no key to
  marks or bookmarks; whether the file finder offers several matches
  (backlog).
* **Checks on his own setup**, when ext 3 and ext 4 start: how Claude
  Code takes a bracketed paste and a trailing Enter, kitty remote
  control, zellij passing paste markers, Claude Code's hook payload.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty and stay online for Andreas's SQL Server.
  Brief every agent the same.
* One heavy check at a time: never two cargo commands in one
  worktree (`cargo xtask red` included), never two stress or mutants
  runs at once, never a shared `CARGO_TARGET_DIR`.
* Check `df` before a wave: each worktree's `target/` takes 40–70 GB.
  At most two building worktrees. A full disk looks like flaky tests.
* File-watch tests time out when another project's codegraph server
  holds the inotify watches: count them right before a run before
  suspecting the code.
* `cargo xtask red` skips feature-gated tests; check those by hand
  with `--features`.
* Merge `main` into a story branch; do not rebase (red commits stay
  intact).
* A branch that changes a command runs `cargo xtask docs`.
* No test may start a real external program (opener, editor): it sits
  behind a slot the tests replace.
* Agents leave background cargo and `until grep` loops behind: stop
  the agent (`TaskStop`) before checking in its worktree. Stop
  processes by PID only, never `pkill -f`.
* cargo-mutants: `-j 2 --in-diff`, `CARGO_PROFILE_DEV_DEBUG=0`, each
  crate in its own run with `--features tree-sitter`, xtask with
  `--in-place`.
* No stress or soak runs overnight.
* To see a change in the binary Andreas uses, build with
  `cargo build --release`.

## Where to find more

* Plan and progress: `plan/README.md`, the track READMEs,
  `python3 plan/status.py`. A milestone's adjustment reports, review
  findings and demo results are in its `notes.md`, beside its story
  files.
* Decisions: `docs/decisions.md` (D1–D9, P1–P83; the next is P84).
* What happened, and why: `plan/journal.md`.
* Working method: `docs/execution-guide.md`; rules: `CLAUDE.md`.
