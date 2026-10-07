# Mouse events

As a reader
I want my clicks, drags and scrolls to be understood correctly at the
exact cell I pointed at
so that mouse interaction in codeless (later: link clicks, scrollbar
drag, text selection) lands where I actually clicked, not a cell or
two off.

## Refinement

* Parses SGR mouse sequences (`CSI < Cb ; Cx ; Cy M` / `m`, from
  modes 1000/1002/1006 enabled by `mouse-modes`) into a small internal
  event type: click (button, cell position), drag (button, from/to
  cell), wheel (up/down, cell position). Coordinates are 1-based cell
  positions as the terminal reports them, converted to the same
  0-based or 1-based convention the rest of codeless's position model
  uses (`Pos`/`Range` in `architecture.md`), not left in terminal
  convention.
* This is a pure parsing function over bytes already read from the
  terminal: `parse_sgr_mouse(bytes) -> Option<MouseEvent>`. It does
  not decide what a click *does* — mapping a mouse event to a command
  (link follow, selection start, scroll) is UI behaviour and belongs
  to the `tui` track's widgets, per the inside-out rule that key
  bindings and widgets appear only in `keys`/`tui` stories.
* Ctrl+wheel is never given special handling here; zellij intercepts
  it for pane resize before it would even reach codeless in most
  configurations, and this story does not add a binding that would
  conflict with it if it did arrive.
* Malformed or partial SGR sequences (for example a sequence split
  across a read boundary on a slow link) must not panic or corrupt
  later parsing; an incomplete sequence is buffered until it is either
  completed or clearly invalid, consistent with the fragmented-input
  handling already proven by the harness for other escape sequences.
* Out of scope: turning parsed events into a `term.mouse` status field
  for the status line — that is `mouse-release`.

## Acceptance criteria

- [x] A left-click SGR sequence at column 5, row 3 parses to a click
      event with cell (5, 3) and the left button.
- [x] A drag sequence (press, motion while pressed, release) parses to
      a single drag event with correct from/to cells.
- [x] Wheel-up and wheel-down SGR sequences parse to the corresponding
      wheel events with no button state.
- [x] Harness test: an SGR mouse sequence fed one byte at a time still
      parses to the correct event once complete.
- [x] A malformed SGR sequence (truncated, or an unrecognised button
      code) returns `None` rather than panicking, exercised by a
      property test over randomly truncated valid sequences.

## Execution notes

* **Crates:** codeless-term.
* **Commands:** none.
* **Depends on:** mouse-modes.
* **Model:** sonnet.
