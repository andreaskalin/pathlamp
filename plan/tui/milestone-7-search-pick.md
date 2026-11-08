# Milestone 7 — Search and pick UI

Goal: project search results on screen as they stream in, and the
fuzzy finders for jumping straight to a file or a heading by typing a
few characters of it.

The stories here draw what `search/milestone-2` and
`search/milestone-3` compute. They consume those milestones' design
notes and do not repeat them, and they follow the patterns established
earlier in this track.

Phase: 4
Depends on: tui/milestone-4, search/milestone-3.

Demo: search the project for a word; results stream in; open one; step
to the next result without returning to the list.

## Design notes (apply to all stories)

* **A project search's results are an ordinary document.** `search/
  milestone-2`'s `results-document` story already produces a document
  of kind `results`, grouped by file, each match a link
  (`docs/architecture.md`, "Document model": "A directory listing and
  a search result list are documents, so history, marks, search and
  selection work in them without special cases"). This milestone draws
  that document kind with the same generic document-view machinery
  `tui/milestone-1` built, plus the grouping its layout carries.
* **Streaming is job progress.** `search.tree` (`search/milestone-2`)
  returns a job at once and reports `search.progressed` and
  `search.finished` events as matches are found. This is the first
  story in this track to redraw in response to a subscribed event
  rather than a command's own return value; the event subscription
  itself is `core/milestone-2`'s `events-over-socket` machinery, used
  here in-process.
* **"Next result" extends `view.goto`, it does not add a namespace.**
  `tui/milestone-2`'s `link-focus` story already extends `view.goto`
  with `target=link`; `results-view` extends it again with
  `target=result direction=next|prev`. Which results document and
  index is "active" is client-side bookkeeping — view state belongs to
  the client (`docs/architecture.md`, "Views and clients") — so
  stepping through results while a different file is on screen needs
  no new core state and no new namespace.
* **The finders are the command prompt's `kind`, not a new UI.**
  `file-finder-ui` and `heading-finder-ui` open the same `prompt.open`/
  `prompt.edit`/`prompt.accept`/`prompt.abort` machinery
  `tui/milestone-4` built, with `kind=files` and
  `kind=headings`, adding only a live candidate list rendered
  with the fuzzy match's highlighted positions. This is why the
  milestone depends on `tui/milestone-4` rather than only on the
  search track.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-7-search-pick/notes.md).

## Stories

* [x] [Enter opens the result on the cursor line](milestone-7-search-pick/results-enter.md) — 2 pts
* [x] [Results view](milestone-7-search-pick/results-view.md) — 7 pts
* [x] [File finder](milestone-7-search-pick/file-finder-ui.md) — 6 pts
* [x] [Heading finder](milestone-7-search-pick/heading-finder-ui.md) — 3 pts
* [x] [Finder fixes found by the mutants](milestone-7-search-pick/finder-fixes.md) — 1 pt (added 2026-10-27)

Total: 19 pts
