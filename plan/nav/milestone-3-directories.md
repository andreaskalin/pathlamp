# Milestone 3 — Directories

Goal: directory navigation that behaves like a file manager, not the
overloaded TOC pane markless reuses for it
(`docs/research/markless.md`, section 4). By the end of this
milestone a directory is a first-class document: listed, classified,
filtered, searchable, expandable into a tree, and it remembers where
the reader was in it.

Phase: 2
Depends on: nav/milestone-1, nav/milestone-2.

Demo:
```
codeless ctl dir.open path=.
codeless ctl dir.find text=arch direction=next   # cursor jumps to the match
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
* Text or binary is decided by extension first, then by content (NUL
  byte heuristic on the first block).

## Stories

* [ ] [Directory listing](milestone-3-directories/listing.md) — 5 pts
* [ ] [File classification](milestone-3-directories/classify.md) — 3 pts
* [ ] [Directories as documents](milestone-3-directories/directory-document.md) — 3 pts
* [ ] [Cursor memory](milestone-3-directories/cursor-memory.md) — 3 pts
* [ ] [Tree view model](milestone-3-directories/tree.md) — 5 pts
* [ ] [Filter and find](milestone-3-directories/filter-and-find.md) — 5 pts
* [ ] [Breadcrumbs](milestone-3-directories/breadcrumbs.md) — 2 pts
* [ ] [Kinds of target](milestone-3-directories/target-kinds.md) — 3 pts

Total: 29 pts
