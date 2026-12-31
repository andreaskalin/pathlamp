# Milestone 10 — Reading polish

Goal: small things for daily reading that Andreas has asked for: rows that can be told apart in a wrapped table, a row number
in the record view, the keys that can follow a prefix, a table's header that stays in view, the current match, a key for
searching text as typed, and coming back after quitting.

Phase: 9 (0.7: Andreas, 2026-12-31, P144)
Depends on: tui/milestone-6, tui/milestone-9, core/milestone-7. Table-header-stays and resume come after core/milestone-8.

Demo: open a document with a table whose cells wrap, and see where each row starts; press `x` on a row and read "row 3/12";
press `g`, wait, and read what can follow; search for `foo(`; quit, and resume there.

## Design notes (apply to all stories)

* Themes are foreground-only (`plan/journal.md`, decisions during
  implementation), so alternate row shading with a background colour
  is not available without changing that.
* Skim these stories before starting: they were written two phases
  ahead.

* **Said by Andreas, 2026-12-31:** dashed lines between the rows of a table, yes. The list of keys after a prefix "sounds really
  nice". Resume, yes. All of it later than 0.4.
* **One search, two ways in.** Pattern and text as typed are two modes of the one engine in `pathlamp-search`; literal-search-key
  adds a key and a prompt, and no second search.
* **The list after a prefix is made from the keys in force**, so that the reader's own profiles (keys 4) show in it by themselves.

## Stories

* [ ] [Rows of a wrapped table can be told apart](milestone-10-reading-polish/table-row-separation.md) — 3 pts
* [ ] [The record view says which row it shows](milestone-10-reading-polish/record-row-number.md) — 1 pt
* [ ] [After a prefix, the status line lists what can follow](milestone-10-reading-polish/prefix-continuations.md) — 2 pts
* [ ] [The active profile can be seen](milestone-10-reading-polish/active-profile.md) — 2 pts
* [ ] [The header of a long table can stay on the screen](milestone-10-reading-polish/table-header-stays.md) — 3 pts (P123; after release 5's large tables)
* [ ] [The current match stands out](milestone-10-reading-polish/current-match.md) — 2 pts
* [ ] [A key for searching the text as typed](milestone-10-reading-polish/literal-search-key.md) — 2 pts
* [ ] [Resume where I was](milestone-10-reading-polish/resume.md) — 5 pts

Total: 20 pts
