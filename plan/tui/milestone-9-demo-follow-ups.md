# Milestone 9 — Demo follow-ups

Goal: fix what Andreas found running the tui 4 demo (2026-10-10):
a line of key hints for the quick glance, help that can be read, a key that clears the search highlight in
every profile, and a prompt cursor that can be seen.

Phase: 3
Depends on: tui/milestone-4.

Demo: the hint line names the keys of the document, changes when `g`
is pressed and when a pane takes focus; `f1` shows the help with no line cut off; search for a word,
accept, and one key removes the highlight in the vi and the emacs
profile.

## Design notes (apply to all stories)

* Both stories change what a key does, not what a command can do,
  except where the help story says otherwise. Profiles are data.

## Stories

In this order: the hint line is the most wanted, the help document the
least urgent (Andreas, 2026-10-10).

* [ ] [A line of key hints](milestone-9-demo-follow-ups/key-hints.md) — 5 pts
* [ ] [A key that clears the search highlight](milestone-9-demo-follow-ups/search-clear-keys.md) — 1 pt
* [ ] [The prompt shows its cursor](milestone-9-demo-follow-ups/prompt-cursor.md) — 1 pt (bug, 2026-10-10)
* [ ] [Help that is not cut off](milestone-9-demo-follow-ups/help-readable.md) — 3 pts

Total: 10 pts
