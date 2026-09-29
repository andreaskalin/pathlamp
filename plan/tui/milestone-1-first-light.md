# Milestone 1 — First light

Goal: the first demonstrable product. Open a markdown file, see it
rendered the way markless renders it, move through it, suspend, and
quit — all as commands, tested on the virtual client before any of
them has a key.

This is the seam where the event loop, the dispatcher, the layout
engine and the terminal capability layer all meet for the first time.
Getting the loop, frame coalescing and the escape-sequence discipline
right here means every later milestone only adds commands and
bindings on top of a working frame.

Phase: 1
Depends on: markdown/milestone-2, term/milestone-1, keys/milestone-1.

Demo: `codeless idea-review.md` in kitty → et → zellij. Scroll by
line, half page, page, paragraph and heading; jump to top, bottom and
50 %; `ctrl-z` and `fg`; `q`.

⚠️ Andreas runs this demo on the real chain. It closes phase 1.

## Design notes (apply to all stories)

* Fenced code blocks are framed but not syntax-highlighted in this
  milestone. Highlighting arrives with markdown/milestone-4 in phase 3.
  Everything else is styled: each run's class is resolved through the
  built-in theme (markdown/milestone-2) and degraded to the terminal's
  capabilities (term/milestone-1) before drawing. A widget never
  chooses a colour itself.

* The main loop owns the session and the dispatcher, and receives
  everything through one channel: terminal input, socket connections,
  signals, file watching, workers (`docs/architecture.md`, "Process
  model"). Commands execute one at a time, in arrival order, so
  behaviour is deterministic and testable without locks.
* Frames are coalesced: many events between two frames give one
  redraw, not one per event. Output is bracketed with
  synchronised-output sequences where `Caps` reports support
  (`research/terminal-compatibility.md`, design rule 6 and section 9).
  Only `codeless-term` ever writes the actual escape bytes.
* Motions are `view.*` commands, tested on the virtual client with
  `keys.feed` and `view.render`, never as raw key handlers.
* Paragraph motion (`{` and `}`) moves by block in the document model,
  not by blank-line-delimited text. The owner notes that in Helix
  these keys do not jump a paragraph (`prompt.md`); this track's
  version works.
* There is a cursor line, separate from the viewport, with a scroll
  margin: moving the cursor near the viewport's edge scrolls the
  viewport rather than letting the cursor run off-screen.
* Bindings come from the base layer and the start of the vi profile
  (`research/web-and-navigator-ux.md`, B4). The base layer uses only
  safe keys — unmodified printable keys, arrows, pgup/pgdn, home/end,
  enter, esc, tab, space, backspace — per the hard rule in
  `CLAUDE.md`.

## Stories

* [ ] [Event loop](milestone-1-first-light/event-loop.md) — 5 pts
* [ ] [Document view](milestone-1-first-light/document-view.md) — 5 pts
* [ ] [Motions](milestone-1-first-light/motions.md) — 5 pts
* [ ] [Current line](milestone-1-first-light/cursor-line.md) — 3 pts
* [ ] [Status line](milestone-1-first-light/status-line.md) — 2 pts

Total: 20 pts
