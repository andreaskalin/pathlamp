# Event loop

As an implementer of a later story
I want one event loop that owns the session and dispatcher and
coalesces frames
so that every later command, key press and render goes through one
deterministic path.

## Refinement

* `codeless-tui`'s main loop owns the `Session` and the dispatcher.
  The input thread, socket connections, the signal thread, file
  watching and the worker pool each send events into one channel
  (`docs/architecture.md`, "Process model"). Commands execute one at a
  time, in arrival order.
* Many events between two frames coalesce into one redraw: drain the
  channel, apply every pending command, then render once, instead of
  rendering per event.
* Output is bracketed with synchronised-output sequences (DECSET/
  DECRST mode 2026) where `Caps` reports support; degrade to a plain
  redraw otherwise (`research/terminal-compatibility.md`, design rule
  6 and section 9: "Use synchronized-output brackets as frame
  boundaries"). Only `codeless-term` writes the escape bytes; this
  loop only asks it to begin and end a frame (`CLAUDE.md` hard rule).
* `q` quits through the dispatcher, bound in the base layer to the
  existing `session.close`, not handled as a raw key check — so
  `codeless ctl session.close` and the `q` key take the same path.
* Suspend (`ctrl-z`) and resume are implemented in `codeless-term`
  (`term/milestone-1`); this loop only needs to treat a resume as a
  full-redraw request, not assume any client state survived
  (`research/terminal-compatibility.md`, section 2: resume is
  idempotent, with a full redraw).
* No command may block the main loop for longer than a frame
  (`docs/architecture.md` hard rule); milestone 1 has no jobs yet, so
  this is a design constraint on this story's own code, not something
  it needs to enforce for others yet.

## Acceptance criteria

- [ ] Feeding 20 `view.scroll` commands between two `view.render`
      polls on the virtual client produces exactly one recorded
      redraw, not 20.
- [ ] `keys.feed keys="q"` on the virtual client closes the session,
      the same outcome as calling `session.close` directly.
- [ ] `dispatch("view.scroll", {unit:"line", count:1})` and the
      equivalent key produce an identical resulting frame from
      `view.render`, proving both paths share the dispatcher.
- [ ] On a virtual client whose `Caps` reports synchronised-output
      support, a redraw is wrapped in the begin/end sequences; on one
      without it, no such sequence is emitted.
- [ ] A resume event after a simulated suspend triggers a full
      redraw rather than a partial one, verified by the redraw
      touching every line of the frame.

## Execution notes

* **Crates:** codeless-tui, codeless-term, codeless-core.
* **Commands:** none (binds the existing base-layer `q` to
  `session.close`).
* **Depends on:** term/milestone-1, keys/milestone-1.
* **Model:** opus.
