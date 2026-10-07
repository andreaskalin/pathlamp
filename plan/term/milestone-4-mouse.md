# Milestone 4 — Mouse

Goal: mouse input that works through zellij without flooding slow
links, and can always be given back to the terminal or multiplexer.

Phase: 3
Depends on: term/milestone-1.

Demo: click and scroll inside codeless in a zellij pane; toggle the
mouse off and select text with zellij's own selection.

## Design notes (apply to all stories)

* Request modes 1000, 1002 and 1006 only, written directly.
  crossterm's `EnableMouseCapture` also enables mode 1003 (any
  motion), which floods slow links.
* Never bind Ctrl+wheel; zellij uses it to resize panes.
* Shift-drag bypasses mouse capture in kitty and zellij, but through
  zellij it selects across the whole screen including frames. The
  release toggle is the better answer.
* `--mouse=never` and a configuration option.

## Stories

* [x] [Mouse modes](milestone-4-mouse/mouse-modes.md) — 3 pts
* [x] [Mouse events](milestone-4-mouse/mouse-events.md) — 3 pts
* [x] [Releasing the mouse](milestone-4-mouse/mouse-release.md) — 2 pts

Total: 8 pts
