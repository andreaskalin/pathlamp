# Milestone 5 — File-manager feel

Goal: the conveniences that make a navigator feel like Norton
Commander or Midnight Commander rather than a pager with a file list:
previewing without committing to opening a pane, bookmarking a
directory, stepping between sibling files, quick path entry, and
knowing what you have already looked at.

Phase: 4
Depends on: nav/milestone-3.

Demo: step to the next file in the directory without opening the
pane, bookmark a directory, and list the files visited in this
project.
```
codeless ctl dir.sibling direction=next
codeless ctl bookmark.set name=here path=.
codeless ctl nav.visited | jq -r '.entries[].path'
```

## Design notes (apply to all stories)

* Bookmarks and the visited list persist in the XDG state directory,
  per project root.
* The preview is model data for a client to draw: the parsed first
  screen of the entry under the cursor, produced as a job and
  debounced.
* Path completion is a completion provider used by the prompt in the
  terminal UI track.

## Adjusted (2026-10-18, against the code)

Each story carries its own section. What applies to the milestone:

* **The design notes, corrected.** There is no state directory yet
  (`codeless_platform::dirs` has `runtime_dir` and `cache_dir`), and
  the per-project storage is a `state.rs` module in codeless-core
  (bookmarks adds it, visited reuses it), not codeless-nav, which has
  no serde. The preview is a job in the jobs framework and ends with
  `dir.finished`, the framework's `<namespace>.finished`; there is no
  `dir.preview_finished`, and the debounce is a cancellable wait in
  the job's worker. Path completion already exists as
  `prompt.complete`'s provider in core
  (`commands/prompt.rs::complete_path`, tui 4), and the tui's `tab`
  calls it; quick-go moves it to codeless-nav and makes it document-
  and project-aware instead of wiring a new one.
* **No client in this milestone.** No tui or keys story draws a
  preview, a bookmark list or the visited list, and none binds a key
  to these commands; the viewer follows the session's generation, so
  `dir.sibling` and `bookmark.jump` through `codeless ctl` move it
  today, and `dir.preview` and `nav.visited` are JSON until a client
  wants them. The demo holds as written: `path=.` in `bookmark.set` is
  the current document's directory, through quick-go's `resolve_path`.
* **The state directory, shared with search 2's search-history
  (P60 (6)).** Both stories specify the same
  `codeless_platform::dirs::state_dir()` and `state_dir_in(var)`:
  `$XDG_STATE_HOME/codeless`, else `~/.local/state/codeless`; on macOS
  `~/Library/Application Support/codeless`; on Windows
  `%LOCALAPPDATA%\codeless\state`; `None` when the environment names
  no place, and then nothing is persisted and nothing fails; an empty
  or relative variable counts as unset, as `cache_dir_in` has it; the
  directory is not created until something is written. Whichever story
  lands first adds the two functions with their tests; the other
  rebases and adds nothing. On 2026-10-18 tree-search is still on its
  branch and search-history is search 2's wave 2, so it most likely
  lands first; bookmarks (wave 2 here) checks `dirs.rs` when it is
  dispatched. In the core the directory reaches the session from its
  owner, `crates/codeless/src/term_commands.rs::session()`, through
  `Session::set_state_dir`, into one `StateDir` slot
  (`crates/codeless-core/src/state.rs`) that bookmarks, visited and
  search-history's handler read (question 1); the per-project files
  are `<state>/<kind>/<key>.json` with one project key (question 2).
  Search-history's "the directory is an argument" holds:
  codeless-search reads no environment; its handler takes the
  directory from the slot.
* **Waves.** Wave 1, in parallel worktrees: quick-go (codeless-nav
  `complete.rs` and `lib.rs`; core `commands/fs.rs`, `nav.rs`,
  `prompt.rs`), sibling-step (`commands/dir.rs` only), preview
  (`commands/preview.rs` new, `commands/mod.rs`, `commands/doc.rs`,
  `session.rs`, codeless-config, `docs/configuration.md`). They edit
  no file in common. Wave 2: bookmarks (codeless-platform `dirs.rs` if
  still needed; core `state.rs` new, `commands/bookmark.rs` new,
  `mod.rs`, `fs.rs`, `sym.rs`, `session.rs`;
  `crates/codeless/src/term_commands.rs`), which uses quick-go's
  `resolve_path`. Wave 3: visited (codeless-nav `visited.rs`; core
  `open.rs`, `nav.rs`, `state.rs`, `session.rs`), which uses
  bookmarks' `state.rs`. Bookmarks and visited may be one agent's two
  stories in one worktree when agents are short; they stay two
  stories with their own red commits.
* **Split roles:** none of the five (no sanitising, no source mapping,
  no main-loop change; the preview is a job in the jobs table).
* **Contracts.** The five commands are in `command-api.md`'s catalogue
  and `command-signatures.md`'s table already; no namespace, parameter
  or crate dependency is added. Two result cells read `—` where the
  story now returns the location (`dir.sibling`, `bookmark.jump`, as
  `dir.enter` and `mark.jump` do); that correction is the
  orchestrator's, not a subagent's (question 10). The command
  reference is `rpc.discover`; there is no file to regenerate.
* **Decided by Andreas on 2026-10-25: all ten as recommended (P70 in `docs/decisions.md`).**
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) the state directory is given by the session's owner
  (`term_commands::session()` →
  `Session::set_state_dir(dirs::state_dir())`) and `Session::new()`
  has none, so in-process tests persist nothing unless they ask; not
  read lazily from the environment as `Indexing::cache_dir` is, which
  would make every test that opens a file write into the developer's
  `~/.local/state/codeless` [yes]; (2) one project key for every
  per-project file, `codeless_fs::project_key(root)` (FNV-1a of the
  canonical root's bytes, as `codeless_index::hash`, in hex), used by
  bookmarks, visited and search-history, each under its own
  `<state>/<kind>/` [yes; search-history's "copy it" becomes "call
  it"]; (3) a visit is recorded whenever a file document becomes
  current, in `Open`, so `doc.open`, `nav.back` and `mark.jump` count
  and directory, results, help and stdin documents never do; not only
  at the history push [yes]; (4) `dir.sibling` steps between files
  only, over directories and over entries that are images or binary,
  with 1002 `dir.no_sibling` at the ends and 1003 `dir.not_a_file`
  from a document that is not a file [yes]; (5) the preview's debounce
  is a cancellable wait of `dir.preview_delay` ms in the job's worker,
  a new `dir.preview` cancelling the pending job, so a client calls it
  on every cursor move [yes]; (6) the preview result is `kind`
  `document` | `directory` | `image` | `binary` with `path`, a
  `document` of the first `dir.preview_blocks` blocks over the first
  64 KiB (a constant) and `truncated`; the options are
  `dir.preview_delay` 100 and `dir.preview_blocks` 64 [yes]; (7)
  `nav.goto`'s `path` is resolved `~`, absolute, beside the current
  document, under its project root, under the working directory, in
  that order (today: the working directory only); `doc.open` and
  `dir.open` are unchanged until missed [yes]; (8) `prompt.complete`'s
  path provider becomes `codeless_nav::complete_path` and reads the
  current document through `other_state::<Open>()`, so the `:` prompt
  completes paths beside the document first, then under the root,
  with `~` [yes]; (9) a bookmark may name a file as well as a
  directory and `bookmark.jump` opens whichever it is; paths are
  stored absolute; a path that does not exist at `set` is refused
  with 1001 [yes]; (10) `dir.sibling` and `bookmark.jump` return the
  `location`, and the orchestrator changes the two `—` cells of
  `command-signatures.md` [yes]. Only (10) touches a contract, and
  only its table. (4) to (8) and (10) block wave 1; (1), (2) and (9)
  wave 2; (3) wave 3.
* **Points 16 → 20**: preview 5 → 6, bookmarks 3 → 4, quick-go 3 → 4,
  visited 3 → 4; sibling-step stays at 2. Models: opus for preview,
  sonnet for the rest (sibling-step was haiku).

## Stories

* [x] [Preview of the entry under the cursor](milestone-5-file-manager/preview.md) — 6 pts
* [x] [Bookmarks](milestone-5-file-manager/bookmarks.md) — 4 pts
* [x] [Next and previous file](milestone-5-file-manager/sibling-step.md) — 2 pts
* [x] [Go to a path with completion](milestone-5-file-manager/quick-go.md) — 4 pts
* [x] [Visited files](milestone-5-file-manager/visited.md) — 4 pts
* [x] [A typed path from a directory listing resolves inside it](milestone-5-file-manager/dir-anchor.md) — 1 pt (added 2026-10-27, from the mutants)

Total: 21 pts

## Milestone end

* **Mutants (2026-10-27):** 150 mutants on the lines today's nav 5
  commits changed: 104 caught, 31 unviable, 15 missed by the mutated
  crate's own tests. All 15 killed by new tests (tests only, merged):
  the preview's delay, cancellation, exact caps and listing errors;
  the visited stamp and `note_visit`; `home_dir`, `document_anchor`
  and `resolve_path`; `read_prefix` at exactly the byte cap. The test
  pass found a bug (a relative path from a directory listing resolved
  beside the directory): story dir-anchor.
* **Demo:** waits for Andreas.

* **Demo passed** (Andreas, 2026-10-31, a release build of `main`): `dir.sibling direction=next` opens `docs/command-api.md`; `bookmark.set name=here path=.`; `nav.visited` lists the visited files, newest first. Milestone ticked.
