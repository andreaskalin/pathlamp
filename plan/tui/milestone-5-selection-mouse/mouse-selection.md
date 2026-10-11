# Selecting with the mouse

As a reader
I want to drag over text to select it and have it copied when I let go
so that dragging over a table or a code block gets me the cell text or
the code, never the frame or the line numbers around it.

## Refinement

* A drag start maps its cell to a source position and calls
  `sel.start mode=char`; each subsequent drag event maps its cell and
  calls `sel.set` with the range from the anchor to that position —
  reusing `select-mode`'s commands rather than adding mouse-specific
  selection state.
* Because both ends are mapped through the layout position map, a drag
  that visually crosses a gutter, a line-number column or a code-frame
  border never includes that column's cells in the resulting `Range`:
  there is no source range to map to, so the map simply has nothing
  there to select. This is the mechanism behind the milestone's demo.
* Release calls `sel.yank target=selection` (this milestone's `yank`
  story), matching markless's copy-on-release behaviour
  (`research/markless.md`, section 4: "Mouse only, whole lines only,
  copies on release") but upgraded to character precision and to
  excluding gutters and frames, which markless cannot do since it has
  no position map (`research/markless.md`, section 6).
* A drag that never moves (press and release at the same cell) clears
  any existing selection rather than yanking a zero-length one, so a
  stray click does not silently overwrite the clipboard.
* Shift-drag is documented, not handled: it bypasses codeless's mouse
  capture entirely in kitty and zellij, giving the terminal's or
  multiplexer's own native selection instead
  (`research/terminal-compatibility.md`, section 0). This story does
  not need to do anything for it to work.
* Out of scope: selecting across a pane boundary, and any selection
  gesture other than a straight click-drag-release.
* **As built (2026-10-11), for the demo:**
  * The terminal layer reports each motion with the button held
    (`MouseEvent::Motion`); a motion is `sel.set`, the release is
    `sel.set` and `sel.yank target=selection`, and a click with a
    selection active is `sel.clear`. `sel.start` is not called.
  * `mouse::drag_range` gives a drag's range as a pure function of the
    view: the characters between the two cells, the one under each
    included, by the selection's own cluster rule (the test author had
    the end exclusive; the orchestrator changed it).
  * A cell that shows nothing of the source stands for the nearest
    character on the pointer's side, so a separator, a gutter or the
    space after a line adds nothing beyond the pointer. A row that
    draws markup only (the top or bottom of a code block's frame, a
    table's rule) stands for the nearest row with text on the side the
    drag covers, and `mouse::source_offset` gives `None` for its cells
    (the position map maps a frame row to its fence; the client does
    not select through that).
  * A drag that starts in the document gives it the focus, as a click
    does.
  * A selection is a range of the source: a drag from inside a link's
    text copies the markup between its ends (`go](other.md) and w`),
    as a selection of bold text copies `**bold**`. Whether a copy
    should be the rendered text is a design question for Andreas.
  * Split roles. Five given tests could not pass under any
    implementation and were corrected on the orchestrator's ruling
    (commit "five given tests are corrected", read line by line by the
    orchestrator). Mutants on the diff: 74, one survivor, removed as
    redundant code.

## Acceptance criteria

- [x] A drag from a cell inside a code block's first code column to a
      cell several lines down, on a fixture with line numbers on,
      produces a `sel.get` result containing the code text with no
      line-number digits and no frame characters (`┌`, `│`, `└`).
- [x] A drag whose start and end cell are the same clears any prior
      selection and does not call `clip.copy`.
- [x] Release after a non-empty drag calls `sel.yank` with
      `target=selection`, verified as a `clip.copy` call with the
      dragged text.
- [x] A drag across a wide table's column separators (`│`) on a
      fixture excludes the separator characters from the selected
      text, matching what the position map reports for those cells.
- [x] Property test: for any drag between two cells that both map to a
      valid source position, the resulting selection's text is a
      substring of the document's source text (never includes
      synthesised frame or gutter characters).

## Execution notes

* **Crates:** codeless-tui (drag-to-cell tracking and release
  handling).
* **Commands:** none new (sel.start, sel.set, sel.yank).
* **Depends on:** select-mode, yank; mouse-navigation (drag event
  delivery); term/milestone-4.
* **Model:** sonnet.
