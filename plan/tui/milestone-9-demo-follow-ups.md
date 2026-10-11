# Milestone 9 — Demo follow-ups

Goal: fix what Andreas found running the tui 4 and term 4 demos
(2026-10-10): a quick glance at the keys, help that can be read, a
key that clears the search highlight in every profile, and a prompt
cursor that can be seen.

Phase: 3
Depends on: tui/milestone-4.

Demo: `f1` opens help on a one-screen key sheet, grouped, nothing cut
off; `space` pages into the full reference; `q` or `f1` returns to the
line left. Search for a word, accept, and `esc` removes the highlight
in the vi and the emacs profile. In the prompt, the cursor is visible
when moved back with the arrows.

## Design notes (apply to all stories)

* Both stories change what a key does, not what a command can do,
  except where the help story says otherwise. Profiles are data.

## Stories

The two small ones first; then help as a document, the labels, and
the key sheet, which needs both.

* [x] [The prompt shows its cursor](milestone-9-demo-follow-ups/prompt-cursor.md) — 1 pt (bug, 2026-10-10)
* [x] [A key that clears the search highlight](milestone-9-demo-follow-ups/search-clear-keys.md) — 1 pt
* [x] [Help that is not cut off](milestone-9-demo-follow-ups/help-readable.md) — 3 pts
* [x] [Every bound command has a short label](milestone-9-demo-follow-ups/key-labels.md) — 3 pts
* [x] [The help opens on a one-screen key sheet](milestone-9-demo-follow-ups/key-sheet.md) — 3 pts
* [x] [Search highlights do not follow to another document](milestone-9-demo-follow-ups/stale-search-marks.md) — 2 pts (bug, 2026-10-10)
* [ ] [From a key on the sheet to its entry in the reference](milestone-9-demo-follow-ups/help-links.md) — 4 pts (from the demo, 2026-10-11)

Total: 17 pts
