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

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-2-project-search/notes.md).

## Stories

* [x] [Searching a tree](milestone-2-project-search/tree-search.md) — 6 pts
* [x] [Search scopes](milestone-2-project-search/scopes.md) — 4 pts
* [x] [Results as a document](milestone-2-project-search/results-document.md) — 5 pts
* [x] [Search history](milestone-2-project-search/search-history.md) — 4 pts
* [x] [Search within budget](milestone-2-project-search/search-budget.md) — 5 pts

Total: 24 pts

* **Demo passed** (Andreas, 2026-10-31, a release build of `main`): `search.tree` in a subtree (71 files with `fn main` under `crates/`), by type (rust and markdown: 7 files, not capped) and over the visited files (`docs/architecture.md`, `README.md`). Milestone ticked.
