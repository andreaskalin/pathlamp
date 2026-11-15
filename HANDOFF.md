# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars come from `python3 plan/status.py`, never from
here.

Updated 2026-11-15.

## Now

* Nothing runs. `main` is clean; no story branch is open. The
  worktrees `stress-main` and `verify-main` in `../codeless-wt/` are
  for checks.
* `main` is ahead of `origin/main` (GitLab, `andreas.kalin/codeless`)
  by this session's commits. Only Andreas pushes. His desktop's SSH
  agent (GNOME's) asks for the passphrase in a desktop dialog that a
  Claude Code session or an `et` login cannot reach: `ssh-add` the key
  in a terminal first, or push with `SSH_AUTH_SOCK= git push`.
* v0.1 is complete. The six bug stories from the 2026-11-14 demos are
  merged (`plan/journal.md`, 2026-11-15). windows-opener and
  windows-open-executables are merged but unticked: each has one
  criterion Andreas checks on Windows.
* ext 2 is ticked (its mutants caught). markdown 5 is demoed and
  waits for its mutants (below; the run started 2026-11-15 in
  the `verify-main` worktree).

## Next, in order (no answer from Andreas needed)

1. markdown 5's milestone-end `cargo mutants`: about 880 mutants
   (codeless-tui 342, codeless-source 153, codeless-layout 144, …), a
   full daytime run, crate by crate. The stories were committed
   straight onto `main`, so the code is found by commit message and
   turned into a net diff of the lines still in `main` (`git blame` at
   HEAD), as ext 2's notes describe. Then tick markdown 5.
2. Release 2 **window-property-flaky** (3 pts, sonnet): two property
   tests (codeless-tui's window property, codeless-layout's
   `source_wrap`) each failed once in an `xtask red` run, and the case
   was deleted with red's worktree. First make `xtask red` keep the
   output and regression files; split roles if layout's source
   mapping needs a fix.
3. Phase 5: code 3, ext 3, ext 4, git 1, git 2. Adjust each against
   the code before its first dispatch.

## Waiting on Andreas

* **Windows checks** (a VM on his laptop, 2026-11-15): release 2
  windows-opener's last criterion (`user.open_with path=a&calc.txt`
  opens the file, no calculator) and windows-open-executables'
  (`path=build.js` refused with 1003 `open_with.executable`; opened
  with an `[open_with.js]` rule). Build: VS Build Tools (C++
  workload), rustup, `cargo build --release`.
* **The project's name.** Shortlist: pathlamp, linewalk,
  filelantern/textlantern. Blocks release 2's rename story, and with
  it publishing, release builds, the pipeline and packages.
* **Release builds' 11 questions**, each with a recommended default:
  `plan/release/milestone-2-packaging/release-builds.md`.
* **How macOS and Windows are tested** (P71 (1), D3 in
  `docs/decisions.md`). Blocks term 5's macos, windows and
  windows-pipe stories.
* **Accounts** for crates.io (the private GitHub account, never
  `andreaskalin-rs`), the AUR and a Homebrew tap: release 2.
* **Tree search's file-size limit** (release 2 tree-search-file-size,
  from the 2026-11-15 security review): recommended, skip files over
  64 MiB, count them in the result, option `search.max_file_size`.
* **code 3's questions 13-16** (`plan/code/milestone-3-external-indexes/notes.md`,
  "Re-checked 2026-11-15", each with a default): 13, a name tier 1
  lacks while codegraph runs (keep error 1001, `job` in its data;
  blocks later-answers); 14, `DO_NOT_TRACK=1` for codegraph (yes;
  blocks codegraph-provider); 15, no codegraph on Windows for now;
  16, an unsorted `tags` file over 8 MiB gives no answer (blocks
  tags-provider). provider-interface needs none of them.
* **git 1's questions 7-8** (`plan/git/milestone-1-blame/notes.md`,
  "Re-checked 2026-11-15"): 7, git runs programs a repository's own
  config names (default: git only when asked; `--no-ext-diff`,
  `--no-textconv`, `--no-show-signature`, `core.fsmonitor=false`;
  blocks commit-show, blame-view); 8, 64 MiB per git stream (blocks
  commit-show). git-crate and blame-parser need neither.
* **ext 4's questions 6-9** (`plan/ext/milestone-4-agent-follow/notes.md`,
  "Re-checked 2026-11-15"): 6, a tree only partly watchable (go on,
  say why in `unwatched`); 7, no tree watching on macOS for now
  (1004, point to the hook recipe); 8, the mouse pauses following
  (yes); 9, no on-screen sign of following yet. ⚠️ Check Claude
  Code's `PostToolUse` payload before agent-hook-recipe merges.
* **ext 3's questions 4-7** (`plan/ext/milestone-3-send-to-terminal/notes.md`,
  "Re-checked 2026-11-15"): 4, use `zellij action paste`; 5, kitty only
  over a socket; 6, send to a target without bracketed paste anyway,
  with a warning in the docs; 7, tag characters become U+FFFD in a
  send, `user.send dry=true`, docs say the source is sent.
* **Hidden tag characters in the viewer** (release 2
  hidden-tag-characters): U+FFFD (England/Scotland/Wales flags lose
  their shape) or a visible marker naming the hidden text.
* **Small open choices**: vi/emacs keys for marks and bookmarks; the
  file finder offering several matches (backlog).
* **Checks on his own setup**, when ext 3 and ext 4 start: Claude
  Code's bracketed paste and trailing Enter, kitty remote control,
  zellij passing paste markers, Claude Code's hook payload.
* **Push** `main`.

## Known, not yet a story

* `cargo clippy --target x86_64-pc-windows-gnu -p codeless-core`
  fails on `drop(ignored)` in `commands/user.rs`
  (`clippy::drop_non_drop`): for term 5's Windows stories.
* The tests' isolated homes (`codeless-*-home-*` in the temp
  directory) are never removed; small, but they pile up.

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. Brief every agent the same.
* One heavy check at a time per worktree, at most two building
  worktrees, never two stress or mutants runs at once, never a shared
  `CARGO_TARGET_DIR`. Check `df` before a wave (40–70 GB a worktree).
* `cargo xtask ci`, `red` and `stress` run the tests in a hostile home
  (`fixtures/hostile-home`); a binary test starts codeless through
  `crates/codeless/tests/common` (`codeless()`), never a bare
  `Command`.
* inotify watches held elsewhere time file-watch tests out. `xtask
  red` skips feature-gated tests (check by hand). Merge `main` into a
  story branch, never rebase. A changed command runs `xtask docs`.
* Stop an agent before checking its worktree; kill by PID only.
* No test starts a real external program (opener, editor).
* cargo-mutants: `-j 2 --in-diff`, `CARGO_PROFILE_DEV_DEBUG=0`, one
  crate a run; `--features tree-sitter` only for codeless and
  codeless-core; xtask with `--in-place`.
* No stress, soak or mutants runs overnight. Andreas's binary:
  `cargo build --release`.

## Where to find more

* Plan and progress: `plan/README.md`, the track READMEs,
  `python3 plan/status.py`. A milestone's adjustment reports, review
  findings, mutants and demo results are in its `notes.md`.
* Decisions: `docs/decisions.md` (D1–D9, P1–P85; the next is P86).
* What happened, and why: `plan/journal.md`.
* Working method: `docs/execution-guide.md`; rules: `CLAUDE.md`.
