# Milestone 2 — Review

Goal: review what changed in the working tree since the last commit —
the question a human asks every time an agent finishes a session.
List the changed files, open one as a real diff document, step
between its hunks, and see change marks in the gutter while reading
the file normally.

Phase: 5
Depends on: git/milestone-1.

Demo: after an agent has worked, `codeless ctl git.status` lists the
changed files; open one as a diff; step from hunk to hunk; open the
same file as an ordinary document and see added, changed and removed
lines marked in its gutter.

## Design notes (apply to all stories)

* The diff comes from `git diff`, parsed into hunks, and shown as a
  document of kind `diff` (named as a "later" kind in
  `docs/architecture.md`). Each hunk's added and context lines are
  highlighted with the file's own language, using the existing
  `Highlighter` trait from `codeless-highlight` — this story does not
  add a second highlighting path.
* Change marks in the gutter of the *normal* file view (not the diff
  view) show which lines are added, changed or removed relative to
  the last commit. This reuses the same `git diff` data the
  `diff-document` story parses; it does not invent a second way of
  computing changes.
* Hunk-to-hunk movement is `view.goto target=hunk
  direction=next|prev`, the same command that moves between headings,
  links and search results. The `git` namespace gains no command for
  it.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-2-review/notes.md).

## Stories

* [ ] [Changed files](milestone-2-review/changed-files.md) — 3 pts
* [ ] [Status again, in the right repository](milestone-2-review/status-refresh.md) — 2 pts (found 2026-12-07 by changed-files' tests)
* [ ] [Diff as a document](milestone-2-review/diff-document.md) — 7 pts (6 before 2026-12-07)
* [ ] [How a diff looks](milestone-2-review/diff-look.md) — 2 pts (3 before 2026-12-07)
* [ ] [Moving between hunks](milestone-2-review/hunk-navigation.md) — 3 pts
* [ ] [Change marks in the gutter](milestone-2-review/gutter-marks.md) — 6 pts (5 before 2026-12-07)

Total: 23 pts (20 before the re-check of 2026-12-07, 21 without status-refresh)
