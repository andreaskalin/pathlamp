# Navigating with the mouse

As a reader
I want to click a link to follow it, click in a pane to jump there,
scroll with the wheel, and click to place my cursor
so that the mouse works for reading the way it does in markless, in
terminals that support it.

## Refinement

* `term/milestone-4`'s `mouse-events` story delivers click, drag and
  wheel events with cell coordinates on the event channel. This story
  is the client-side handling: turning a cell into a document action.
* A click's cell is converted to a source position through the layout
  position map (the same map selection and hit-testing already use),
  then checked against `doc.links` for a link whose source range
  contains that offset. A hit calls `nav.follow`; a miss places the
  cursor there via `view.cursor`.
* A click inside a pane (`toc`, `dir`, `results`) moves that pane's own
  cursor to the clicked entry and focuses the pane, the mouse
  equivalent of the pane's own next/prev-entry motion — it does not
  bypass the pane's existing selection/filter state.
* Wheel events call `view.scroll` with a small fixed line count,
  matching the keyboard's line-scroll unit, not a page — consistent
  with how `j`/`k` and the wheel should feel the same.
* Only modes 1000 (click), 1002 (drag) and 1006 (SGR extended
  coordinates) are requested; 1003 (any-motion) is never enabled, so a
  slow link is not flooded with motion events
  (`research/terminal-compatibility.md`, section 3). `ctrl-wheel` is
  never bound to anything in codeless, since zellij uses it for pane
  resize (`research/terminal-compatibility.md`, section 0).
* Out of scope: dragging to select (its own story) — this story only
  handles a click and a wheel tick, both single events.

* **As built (2026-10-10; split roles):** a mouse report goes from
  the reader (`Input::Mouse`) through the client to the loop's
  `Event::Mouse` and the front end's `gesture` hook, and ends in
  commands. `codeless_tui::mouse::hit` says what a cell is: outside,
  chrome, a pane and its entry, or a document cell with its source
  line, offset and link; `mouse::source_offset` is what
  `mouse-selection` calls. One function gates everything: nothing
  happens unless reporting is on, nor while the prompt, the hints or
  a question is open; a left click does nothing while a selection is
  active. A link click focuses the link and is `nav.follow` (through
  `view.follow` for an external URL, so P44 applies). A click in a
  pane selects and focuses and does not open; a click on an entry of
  a directory listing in the document area follows it, since it is a
  link. The wheel is `j`/`k` on what is under the pointer and keeps
  the focus. Seven given tests asked for what no implementation can
  give and were corrected by the orchestrator. Also fixed:
  `view.cursor` and `view.goto` on a table row's source line landed
  on the divider above it. Modifier bits are dropped by the terminal
  layer, so a ctrl-wheel that arrives scrolls a line.

## Acceptance criteria

- [x] A click event at a cell inside a rendered link's screen area
      calls `nav.follow` with that link's id, verified via a changed
      `doc.info` location.
- [x] A click event at a cell with no link places the cursor there,
      verified via `view.cursor`'s reported position matching the
      cell's mapped source offset.
- [x] A click event inside the directory pane's rendered rows moves
      that pane's cursor to the clicked entry, without changing the
      main document.
- [x] A wheel-down event scrolls the viewport by the same line count a
      single `j` press does, verified via `view.info`'s top line.
- [x] Feeding a raw SGR mouse sequence for mode 1003 (any-motion) to
      the harness produces no scroll or selection event: the mode is
      never requested, so such input cannot arrive over a correctly
      configured terminal, and the test documents that assumption
      rather than silently passing.

## Execution notes

* **Crates:** codeless-tui (event translation), codeless-core (calls
  into nav.follow, view.cursor, view.scroll — no new handlers).
* **Commands:** none new (nav.follow, view.cursor, view.scroll,
  pane-local cursor commands from tui/milestone-3).
* **Depends on:** term/milestone-4 (mouse modes and events);
  tui/milestone-2 (link resolution), tui/milestone-3 (pane cursors).
* **Model:** sonnet.
