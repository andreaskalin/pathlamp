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

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-5-file-manager/notes.md).

## Stories

* [x] [Preview of the entry under the cursor](milestone-5-file-manager/preview.md) — 6 pts
* [x] [Bookmarks](milestone-5-file-manager/bookmarks.md) — 4 pts
* [x] [Next and previous file](milestone-5-file-manager/sibling-step.md) — 2 pts
* [x] [Go to a path with completion](milestone-5-file-manager/quick-go.md) — 4 pts
* [x] [Visited files](milestone-5-file-manager/visited.md) — 4 pts
* [x] [A typed path from a directory listing resolves inside it](milestone-5-file-manager/dir-anchor.md) — 1 pt (added 2026-10-27, from the mutants)

Total: 21 pts
