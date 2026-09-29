# Feeding keys for tests

As an implementer of a later story
I want to feed a key sequence as if it had been typed and see what it
dispatched
so that I can write end-to-end tests of key bindings without a real
terminal.

## Refinement

* `keys.feed keys="g g"` parses the string with the `notation` and
  `sequences` parsers and pushes each resulting `Key` through the same
  resolution path a real terminal key event would use, in the
  session's currently active context.
* The command returns the command string(s) actually dispatched — zero
  if the sequence is left pending (for example mid-timeout) — so a
  test can assert both on the outcome and on "nothing happened yet".
* `keys.feed` does not wait out the pending-sequence timeout by
  default. A `wait=true` parameter blocks until the timeout fires, so
  a test can assert on the timeout-based resolution of an ambiguous
  prefix (the "`g` bound directly and also a prefix" case from
  `sequences`).
* This is the one place in the keymap family that touches the
  session's active context and actually dispatches a command —
  everything below it is pure — so it lives in `codeless-core` as a
  command, not in `codeless-keymap`.
* Out of scope: reading raw terminal bytes. `keys.feed` always takes
  already-typed key notation, never an escape sequence; that
  translation belongs to the `tui`/`term` tracks.

## Acceptance criteria

- [x] `codeless run keys.feed keys="g g"` in a fresh document session
      returns the command `g g` resolves to. (The scrolling half moved
      to tui/milestone-1 `motions`: no view commands existed yet.)
- [x] `keys.feed keys="g"` alone, where `g g` is bound but bare `g` is
      not, returns no dispatched command without `wait=true`.
- [x] `keys.feed keys="g" wait=true` blocks for the pending-sequence
      timeout, then reports no dispatched command.
- [x] `keys.feed keys="5 j"` dispatches the command bound to `j` with
      `count=5`, matching the `sequences` story's count handling.
- [x] Feeding an unbound key returns success with an empty dispatched
      list, not an error.

## Execution notes

* **Crates:** codeless-core.
* **Commands:** keys.feed.
* **Depends on:** layers.
* **Model:** sonnet.
