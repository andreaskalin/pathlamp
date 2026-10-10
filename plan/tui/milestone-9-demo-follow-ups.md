# Milestone 9 — Demo follow-ups

Goal: fix what Andreas found running the tui 4 demo (2026-10-10):
help that can be read, and a key that clears the search highlight in
every profile.

Phase: 3
Depends on: tui/milestone-4.

Demo: `f1` shows the help with no line cut off; search for a word,
accept, and one key removes the highlight in the vi and the emacs
profile.

## Design notes (apply to all stories)

* Both stories change what a key does, not what a command can do,
  except where the help story says otherwise. Profiles are data.

## Stories

* [ ] [Help that is not cut off](milestone-9-demo-follow-ups/help-readable.md) — 3 pts
* [ ] [A key that clears the search highlight](milestone-9-demo-follow-ups/search-clear-keys.md) — 1 pt

Total: 4 pts
