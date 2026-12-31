# Milestone 10 — Reading polish

Goal: small things for daily reading, four of them asked for by Andreas on
the tui 4 and tui 6 demos (2026-10-10), planned late on purpose: rows that can be told
apart in a wrapped table, a row number in the record view, the keys that can
follow a prefix, and a way to see which key profile is active; and a table's header that stays in view.

Phase: 6
Depends on: tui/milestone-6, tui/milestone-9, core/milestone-7 (P139).

Demo: open a document with a table whose cells wrap, and see where
each row starts; press `x` on a row and read "row 3 of 12"; ask the
viewer which profile is active and get `vi` on a fresh install.

## Design notes (apply to all stories)

* Themes are foreground-only (`plan/journal.md`, decisions during
  implementation), so alternate row shading with a background colour
  is not available without changing that.
* Skim these stories before starting: they were written two phases
  ahead.

## Stories

* [ ] [Rows of a wrapped table can be told apart](milestone-10-reading-polish/table-row-separation.md) — 3 pts
* [ ] [The record view says which row it shows](milestone-10-reading-polish/record-row-number.md) — 1 pt
* [ ] [After a prefix, the status line lists what can follow](milestone-10-reading-polish/prefix-continuations.md) — 2 pts
* [ ] [The active profile can be seen](milestone-10-reading-polish/active-profile.md) — 2 pts
* [ ] [The header of a long table can stay on the screen](milestone-10-reading-polish/table-header-stays.md) — 3 pts (P123; after release 5's large tables)

Total: 11 pts
