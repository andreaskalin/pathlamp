# Milestone 3 — Fuzzy finding

Goal: find a file or a heading by typing a few characters of it, the
way a fuzzy file picker does, built on the same walked file list as
project search.

Phase: 4
Depends on: search/milestone-2.

Demo: `pathlamp ctl search.files pattern=arch --wait` returns
`docs/architecture.md` first (`.matches[0].path`).

## Design notes (apply to all stories)

- This milestone adds `search.files` and `search.headings`, owned by
  this track per `docs/command-api.md` and `docs/command-signatures.md`.
- Match positions are returned with every result, so a client can
  highlight the matched characters, not just show a score.
- The file list for `search.files` comes from the same walker as
  project search (milestone 2), so the two features agree about
  ignore rules and binary detection.
- The fuzzy branch of the directory and table-of-contents list filter
  is composed in the `dir.filter` command handler in `pathlamp-core`,
  not inside `pathlamp-nav`, since `pathlamp-nav`'s allowed
  dependencies (`model`, `fs`) do not include `pathlamp-search`.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-3-fuzzy/notes.md).

## Stories

* [x] [Fuzzy matching](milestone-3-fuzzy/fuzzy-matcher.md) — 4 pts
* [x] [Finding files](milestone-3-fuzzy/file-finder.md) — 6 pts
* [x] [Finding files stays within a frame](milestone-3-fuzzy/files-within-a-frame.md) — 3 pts
* [x] [Finding headings](milestone-3-fuzzy/heading-finder.md) — 2 pts
* [x] [Fuzzy option for list filters](milestone-3-fuzzy/list-filter-fuzzy.md) — 4 pts

Total: 19 pts (files-within-a-frame split off file-finder)
