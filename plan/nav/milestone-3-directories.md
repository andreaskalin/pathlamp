# Milestone 3 — Directories

Goal: directory navigation that behaves like a file manager, not the
overloaded TOC pane markless reuses for it
(`docs/research/markless.md`, section 4). By the end of this
milestone a directory is a first-class document: listed, classified,
filtered, searchable, expandable into a tree, and it remembers where
the reader was in it.

Phase: 2
Depends on: nav/milestone-1, nav/milestone-2 (and through them
core/milestone-2 session-state).

Demo:
```
codeless ctl dir.open path=.
codeless ctl dir.find text=docs direction=next   # cursor jumps to docs/
codeless ctl dir.enter                # into docs/
codeless ctl dir.up                   # cursor is on docs/, not on the first entry
codeless ctl dir.filter text=.md      # only markdown files remain
codeless ctl nav.breadcrumbs
```

## Design notes (apply to all stories)

* A listing failure for one entry (permission denied, broken
  symbolic link) is an entry with an error marker, never a failed
  command.
* Sorting: directories first, then natural order, case-insensitive.
  Options for the rest.
* Ignore rules (`.gitignore`) are optional and off by default in the
  directory view; they are on by default in project search.
* The tree model expands and collapses in place. The flat model shows
  one directory. Both are views of the same listing data.
* The list filter and find are generic. The table of contents uses
  the same functions.
* A directory is a document, so it has no cursor of its own: the
  cursor is the session's (`docs/decisions.md`, P1, P17). The client
  moves it with `view.*` and reports it with `nav.update`; "the entry
  under the cursor" is the entry on the session's current line. No
  `dir.next` or `dir.select` command exists.
* The directory pane (tui 3) and breadcrumbs (tui 2) draw these
  commands; they do not exist before this milestone's stories, so
  order: listing, classify, directory-document, cursor-memory, tree,
  filter-and-find, breadcrumbs, target-kinds (the last needs
  `nav.follow` from nav 2).
* Text or binary is decided by extension first, then by content (NUL
  byte heuristic on the first block).

## Stories

* [x] [Directory listing](milestone-3-directories/listing.md) — 5 pts
* [x] [File classification](milestone-3-directories/classify.md) — 3 pts
* [x] [Directories as documents](milestone-3-directories/directory-document.md) — 5 pts
* [x] [Cursor memory](milestone-3-directories/cursor-memory.md) — 3 pts
* [x] [Tree view model](milestone-3-directories/tree.md) — 5 pts
* [x] [Filter and find](milestone-3-directories/filter-and-find.md) — 5 pts
* [x] [Breadcrumbs](milestone-3-directories/breadcrumbs.md) — 3 pts
* [x] [Kinds of target](milestone-3-directories/target-kinds.md) — 3 pts
* [x] [Up and enter from a file](milestone-3-directories/up-and-enter.md) — 2 pts (added by P29)

Total: 34 pts
