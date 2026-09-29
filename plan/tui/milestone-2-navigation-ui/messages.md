# Messages and errors

As a reader
I want messages and errors shown without blocking what I am doing
so that a problem or a confirmation never freezes the keyboard.

## Refinement

* Messages fill the status line's message slot, reserved in
  milestone 1's `status-line` story — they are informational and never
  open a modal dialog or wait for a keypress to dismiss (design note:
  "messages never block input").
* Command errors — for example `nav.back`'s code 1002 when history is
  empty — surface here rather than crashing the session or being
  silently swallowed. The dispatcher error's `message` field is what
  is shown; `data.kind` stays a machine-readable string, not shown to
  the user.
* Only one message is shown at a time; a new message replaces the
  previous one rather than queuing.
* Out of scope: an event log or history of past messages — this story
  is the live indicator only.

## Acceptance criteria

- [ ] Calling `nav.back` with empty history produces a message shown
      in `view.render`'s status area with text describing that there
      is nothing to go back to, without the command aborting the
      session.
- [ ] Setting a message does not block subsequent key input: a
      `keys.feed` motion right after a message is set still moves the
      viewport as expected.
- [ ] A second message replaces the first in the status area rather
      than stacking.
- [ ] `view.render` shows an empty message area when nothing has been
      set, matching the empty case from the status-line story.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new (renders dispatcher errors and
  command-issued messages).
* **Depends on:** tui/milestone-1.
* **Model:** sonnet.
