# Resize and redraw

As a reader
I want the screen to redraw correctly whenever my terminal window
changes size or my connection hiccups
so that resizing kitty, or reconnecting through et and zellij, never
leaves stale or corrupted content on screen.

## Refinement

* `view.redraw` (already in the command catalogue) does a full
  redraw: recompute layout for the current width, clear, and repaint
  every visible line. It takes no parameters and never partially
  updates the screen.
* Every resize is treated as a full redraw, unconditionally. codeless
  does not try to diff the old and new sizes; `SIGWINCH` (or the
  client's resize event in headless mode) always triggers the same
  `view.redraw` path a manual redraw command would.
* A manual redraw is also reachable directly, so a reader can force
  one if the screen ever looks wrong without waiting for a resize.
* Reconnect behaviour differs by layer, and the story must survive
  both: et replays buffered output and may deliver a burst of queued
  keystrokes on reconnect (research section 0, `[I]`); zellij reattach
  repaints from its own grid and only sends `SIGWINCH` if the pane
  size actually changed (research section 0, `[I]`). Neither should
  corrupt the screen: a burst of queued input arriving after
  reconnect must be processed as ordinary input, not misread as
  drawing commands.
* Redraw must never block on state assumed from startup (for example
  a cached size that is no longer current); it always re-reads the
  current terminal size before laying out.
* Out of scope: incremental/partial redraw for performance. This
  story is about correctness on resize and reconnect; optimising
  redraw cost is not a goal here.

**Scheduled after tui/milestone-1 `event-loop` and `document-view`**
(decided 2026-09-29): its harness tests need a rendered frame to
reflow, which only exists from there.

## Acceptance criteria

- [x] Harness test: resizing the PTY changes the reported width and
      the next frame reflows to it (a heading that wrapped at 80
      columns does not wrap at 120).
- [x] Harness test: a burst of raw bytes sent immediately after a
      resize (simulating queued et reconnect input) does not corrupt
      the modelled screen; the final screen matches a normal,
      unfragmented resize.
- [x] `view.redraw` is registered and callable as a command. (Reaching
      it through `codeless ctl` against a headless session moved to
      core/milestone-2 `ctl-client`.)
- [x] Two consecutive resizes to the same size produce byte-identical
      output on the second (redraw is idempotent for an unchanged
      size).

## Execution notes

* **Crates:** codeless-term, codeless-core, codeless-tui.
* **Commands:** view.redraw.
* **Depends on:** lifecycle, pty-harness.
* **Model:** sonnet.
