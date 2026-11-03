# Milestone 2 — Project search

Goal: search a subtree, files of a chosen type, every text file, or
the files already visited — as a cancellable job whose first results
appear at once and whose full results land in a document the reader
can navigate like any other.

Phase: 4
Depends on: search/milestone-1, nav/milestone-1, nav/milestone-3.

Demo:
```
codeless ctl search.tree pattern='fn main' scope=subtree path=crates --wait | jq '.files | length'
codeless ctl search.tree pattern=TODO scope=types types='["rust","markdown"]' --wait
codeless ctl search.tree pattern=zellij scope=visited --wait
```

## Design notes (apply to all stories)

- Four scopes: `subtree` (a directory), `types` (file types from the
  `ignore` crate's type definitions), `text` (every file that is not
  binary), `visited` (files visited in this session; also earlier
  sessions once nav/milestone-5 persists the list).
- Ignore rules (`.gitignore`, `.ignore`, hidden files) are on by
  default in project search and can be switched off per search with
  `ignore=false` — the opposite default from the directory view,
  which is deliberate; see the navigation track.
- Binary files are skipped using the search library's own detection
  (the NUL-byte heuristic `grep-searcher` and `ignore` already use),
  so `scope=text` agrees with the rest of codeless about what counts
  as binary.
- Results are capped, with a notice appended when the cap is reached;
  memory stays bounded whatever the size of the tree, because the walk
  streams rather than buffering the whole file list or result set.
- Budget: first results within 100 ms on a repository of 10,000
  files. `docs/research/code-intelligence.md` carries no measured
  figure for this; treat it as a target to measure in CI, not a
  verified fact.
- `codeless-search`'s walker and matcher operate on plain path lists
  and text; they never depend on `codeless-nav` or `codeless-model`
  (crate dependency table, `docs/architecture.md`). Where a scope or a
  result needs nav's visited list or the model's `Document` type, the
  `search.tree` command handler in `codeless-core` supplies or
  assembles it.

## Adjusted (2026-10-15, against the code)

Each story carries its own section. What applies to the milestone:

* **The design notes, corrected.** The binary heuristic is
  `codeless_fs::classify`'s (extension first, then a NUL in the first
  8 KiB), which `walk_while`, `fs.classify` and `doc.open` share;
  `grep-searcher` is not in the tree and is not added. The matcher is
  search 1's `codeless_search::matching_lines` over `regex`; the
  walker is `codeless_fs::walk_while` over `ignore` (both already
  dependencies; `THIRD-PARTY.md` unchanged). The crate dependency
  table lets `codeless-search` depend on `codeless-fs`, so the
  walk-read-match engine is `codeless_search::tree`; the `search.tree`
  handler in `codeless-core` composes it with the session (the visited
  list, the `results` document), as the last note says. The
  `results` document of a search has one id, `results:search.tree`,
  replaced by the next search, which also cancels a running one.
* **Waves.** Wave 1: tree-search alone (the command, the job, the
  progress hook, the empty document current at start, the example
  script). Wave 2, in parallel worktrees once it is merged: scopes
  (`codeless-fs` walk, the engine's scope, the handler's parameters),
  results-document (the handler's progress hook and shape),
  search-history (`codeless-platform` state directory, a new history
  module, a new commands file). They meet only in
  `commands/search_tree.rs`, in different functions. Wave 3:
  search-budget (the cap option, the bench, the allocator test, the
  cancel bound), after all three.
* **Split roles:** none of the five; results-document stops and
  reports if `flat` or `sanitise` would have to change.
* **The demo and the viewer.** Line 1 of the demo is tree-search, lines
  2 and 3 are scopes. The results document grows in place through
  `Open::reload`, which raises the generation, so today's viewer draws
  it as it fills with no tui work; what is left to tui 7 is a prompt
  kind that starts a project search, `view.goto target=result`, and a
  grouped drawing of the list (a heading per file is an option noted
  in results-document). No key is bound in this milestone.
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) no `grep-*` crates, one matcher for every search [yes]; (2) one
  document id `results:search.tree`, a new search cancels and replaces
  [yes]; (3) growth publishes `search.progressed` only, never
  `doc.reloaded` [yes]; (4) `ignore=false` also includes hidden files
  [yes, per the design note]; (5) file-name lines are `line` blocks,
  headings per file left to tui 7 [yes]; (6) `codeless-platform`
  gains the XDG state directory, shared with nav 5 [yes]; (7) option
  names `search.result_cap` 5 000 and `search.history_size` 200
  [yes]; (8) `search.recall` records too, collapsing into the entry it
  repeats [yes]; (9) the bench asserts 1 s and records the measured
  figure, the 100 ms is a target [yes]. None of them changes a
  contract. **Decided by Andreas on 2026-10-17: all nine as
  recommended (P60 in `docs/decisions.md`).** Ready to dispatch,
  wave 1 first.
* **Points 23 → 24**: tree-search 5 → 6, scopes 5 → 4, search-history
  3 → 4.

## From tree-search's review (2026-10-18)

A review of tree-search before its merge found these, left to the
stories named (two others, a progress event larger than 200 matches
and a match that waits for the end of the walk, were fixed in
tree-search):

* **search-budget:** a large text file is read and matched whole
  (`classify` looks at 8 KiB only), so `job.cancel` and a new search
  wait for it, memory peaks at about twice its size, and a matching
  minified line goes into `text` untruncated; and nothing bounds the
  progress reports queued while the main thread does not collect
  (suspended viewer, `codeless run` without `--wait`).
* **results-document:** paths in `files` and `batch` are not passed
  through `flat` (only JSON sees them today) and lose non-UTF-8 bytes
  (`to_string_lossy`); `flat` them before they become entry text.
  `Jobs::on_progress` has no caller until this story, and carries an
  `expect(dead_code)` that this story removes (accepted as a bridge).
* **scopes:** a second `search.tree` without `path`, run from the
  first one's results document, takes the working directory's project
  root (`default_root` of a `results:` id), as results-root found for
  `sym.*` (P63); take the project the first search searched.
* **Backlog-sized, not a story yet:** each search pushes a history
  entry even when the results document is already current, so after
  two searches `nav.back` first lands on the results document itself;
  `search.filter_lines` does the same.

## Milestone end (2026-10-19)

* **Mutants** (`--in-diff` over the milestone's source files, `-j 2`):
  122 mutants, 99 caught, 16 unviable, 1 timeout, 6 missed. Four are
  now caught by tests (the root outside a results document, the column
  of a match, `state_dir` twice); one was a match count nobody read,
  now removed; one is equivalent (`p.path.is_some()` in `start`: with
  no `path` the walk root is the history root, which `record` drops
  anyway). A rerun of the 21 mutants there: 20 caught, that one missed.
* **Demo:** the three lines run against a headless session give 61
  files for `fn main` under `crates`, a types search, a visited
  search; `search.result_cap=10` stops at 10, `capped: true`. Waits
  for Andreas to run it before the milestone is ticked.
* **Left from tree-search's review, not done in search-budget** (needs
  a chunked reader and a rule for truncating `text`, which clients
  see; for Andreas): a large text file is still read and matched
  whole, and a matching minified line goes into `text` untruncated.

## Stories

* [x] [Searching a tree](milestone-2-project-search/tree-search.md) — 6 pts
* [x] [Search scopes](milestone-2-project-search/scopes.md) — 4 pts
* [x] [Results as a document](milestone-2-project-search/results-document.md) — 5 pts
* [x] [Search history](milestone-2-project-search/search-history.md) — 4 pts
* [x] [Search within budget](milestone-2-project-search/search-budget.md) — 5 pts

Total: 24 pts

* **Demo passed** (Andreas, 2026-10-31, a release build of `main`): `search.tree` in a subtree (71 files with `fn main` under `crates/`), by type (rust and markdown: 7 files, not capped) and over the visited files (`docs/architecture.md`, `README.md`). Milestone ticked.
