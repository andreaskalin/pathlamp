# Releasing the mouse

As a reader
I want a key I can press to give the mouse back to my terminal or
multiplexer at any time
so that I can select and copy text with zellij's own selection instead
of codeless's, without quitting codeless first.

## Refinement

* A runtime toggle, exposed through `term.mouse` (already the command
  from `mouse-modes`, extended here rather than duplicated): calling
  it with no change requested reports current state; calling it to
  turn mouse off clears the three SGR modes immediately, and turning
  it back on re-requests them, all without leaving the alternate
  screen or otherwise disturbing the rest of the session.
* This is the preferred answer to native shift-drag selection being
  crude through zellij: shift-drag bypasses mouse capture in both
  kitty and zellij, but through zellij it selects across the whole
  screen including frames and neighbouring panes (research section 0,
  `[I]`), which is confusing. Releasing the mouse first, then using
  zellij's own click-drag selection with mouse capture off, gives a
  clean selection instead.
* The current on/off state is exposed as a field other stories (the
  status line, in the `tui` track) can read; this story does not add
  a status line widget itself — only the state and the toggle command,
  per the inside-out rule.
* Toggling is idempotent and safe to call repeatedly: turning mouse
  off when it is already off, or on when already on, is a no-op that
  still returns success.
* Out of scope: any key binding for the toggle (a `keys`/`tui` story
  binds a key to `term.mouse` once this command exists); this story
  only makes the toggle work through the command.

## Acceptance criteria

- [x] `term.mouse enabled=false` clears the three SGR mouse modes,
      verified by the harness on the bytes sent.
- [x] `term.mouse enabled=true` after that re-requests exactly the same
      three modes as at startup (1000, 1002, 1006), never mode 1003.
- [x] `term.mouse` with no parameters reports the current on/off state
      without changing it.
- [x] Calling `term.mouse enabled=false` twice in a row is a no-op the
      second time and still returns success.
- [x] `term.mouse` is reachable through `codeless ctl term.mouse
      enabled=false` against a headless session and the reported state
      updates accordingly.
      *Note (2026-10-06, after mouse-modes):* `term.mouse` changing the
      state with no terminal entered is 1006 `term.no_terminal`, and
      `serve --headless` has no terminal. Decide before dispatch: the
      virtual client keeps a virtual mouse state (a contract change to
      the `term.mouse` row), or this criterion runs against the viewer
      in a PTY instead.
      *Decided (Andreas, 2026-10-07):* against the viewer in a PTY;
      no contract change, headless keeps 1006.

## Execution notes

* **Crates:** codeless-term, codeless-core.
* **Commands:** term.mouse.
* **Depends on:** mouse-events.
* **Model:** sonnet.
