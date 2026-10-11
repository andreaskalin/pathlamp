# Milestone 5 — Selection and mouse

Goal: copy text with the keyboard and with the mouse, over the whole
chain from a remote host to the local clipboard. markless only offers
mouse selection, by whole lines. This milestone adds keyboard
selection, character-level precision, and a mouse that can be released
back to the terminal or the multiplexer.

Because selection is expressed in source positions through the layout
position map, it excludes gutters, line numbers and code-block frames
by construction, not by a list of special cases to keep in sync with
the renderer.

Phase: 3
Depends on: tui/milestone-4, term/milestone-3, term/milestone-4.

Demo: select three words with the keyboard and yank; paste locally.
Drag with the mouse over a code block with line numbers; the pasted
text has no line numbers and no frame.

⚠️ Andreas runs this demo on the real chain.

**Open, for Andreas (found by `select-mode`, 2026-10-10):** the view
has a cursor line and no cursor column, and there are no word or
character motions. A selection made with `v` and motions is therefore
line-granular (its free end is the start of the cursor's line);
character precision exists through `sel.extend`, `sel.set` and, later,
the mouse. The demo's "select three words with the keyboard" needs a
column cursor and motions for it (`h`/`l`/`w`/`b` in vi are taken or
free in different ways: `w` is "next pane"). That is a design decision
and a story of its own, not planned yet.

## Design notes (apply to all stories)

* **Selection lives in source positions.** A selection is a `Range`
  into the document's text, carried through the same position map
  layout already keeps for link hit-testing
  (`docs/architecture.md`, "Document model": "every block and span
  carries its source range … this is what makes … character-level
  selection … possible"). A gutter or a code-frame border has no
  source range, so it is never part of a selection — this is a
  property of the map, not a rule the selection code has to remember.
* **Two select modes**: by character (a `Range` between two points)
  and by line (whole lines, source-range aligned to line boundaries).
  Both are the same underlying state with a different extend
  behaviour.
* **Yank has more than one target.** The current selection is the
  default, but yanking also works with nothing selected: the current
  line, the focused link's target, or the current location as
  `path:line` — useful for pasting a reference into another program,
  such as an agent's chat.
* **The mouse is a convenience that can be released.** codeless
  requests only SGR modes 1000, 1002 and 1006, never 1003
  (`research/terminal-compatibility.md`, section 3: any-motion mode
  "floods slow links"), and a runtime toggle hands mouse reporting back
  to the terminal or to zellij's own pane-aware selection, with the
  current state shown in the status line
  (`research/terminal-compatibility.md`, design rule 7).

## Stories

* [x] [Selecting with the keyboard](milestone-5-selection-mouse/select-mode.md) — 5 pts
* [x] [Yank](milestone-5-selection-mouse/yank.md) — 2 pts
* [x] [Navigating with the mouse](milestone-5-selection-mouse/mouse-navigation.md) — 5 pts
* [x] [Selecting with the mouse](milestone-5-selection-mouse/mouse-selection.md) — 5 pts
* [ ] [Releasing the mouse](milestone-5-selection-mouse/mouse-release-ui.md) — 3 pts
* [x] [Selecting with the mouse copies only when asked to](milestone-5-selection-mouse/copy-on-select.md) — 3 pts (decided 2026-10-11)
* [ ] [A double click selects a word, a triple click a line](milestone-5-selection-mouse/click-select.md) — 3 pts (asked for 2026-10-11)

Total: 26 pts
