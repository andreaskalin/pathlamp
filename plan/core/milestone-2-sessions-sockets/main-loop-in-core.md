# Main loop in the core

As the author of sockets, jobs and events
I want the main loop to live in `codeless-core`, with the terminal UI
plugged into it
so that core behaviour is tested without the terminal crates, and every
new event source is a core matter, not a terminal UI one.

## Refinement

* `docs/decisions.md`, P21. Phase 1 put the loop in
  `crates/codeless-tui/src/event_loop.rs` (`EventLoop`, `Event`,
  `Turn`, about 270 lines). Its logic is generic: one channel of
  events, block until the first event or the pending key timeout,
  drain the queue in order, dispatch keys through the session's keymap
  exactly as `keys.feed` does, dispatch commands and send results
  back, stop after `session.close`, then let the front end draw once.
  Only drawing, resize, resume and suspend are the terminal's.
* Move the loop into `codeless-core` (a `runtime` module). The front
  end plugs in through a small trait the core defines, for example:
  after a batch, present (draw) given the session; handle a resize or
  a resume; whether a suspend is possible. The exact shape is the
  implementer's, within these rules: `codeless-core` gains no
  dependency on `codeless-term`, `codeless-tui`, ratatui or crossterm;
  the trait has no rows and columns in the core's own logic (a size is
  passed through to the front end).
* `codeless-tui` implements the trait for the terminal client and for
  the virtual client. `ViewState`, `Client`, rendering and `term.*`
  stay in `codeless-tui`.
* Add the event that carries a request line and a reply channel (P5):
  the loop runs `wire::handle_line` on it and sends the encoded
  response, or nothing for a notification. `codeless-rpc` will hand
  lines to a sink built from the loop's sender; it depends on neither
  core nor tui. Batch framing, parse errors and invalid requests are
  `wire`'s, already tested.
* A sender whose receiver is gone, or a reply channel nobody waits on,
  never stops the loop.
* Refactor first, behaviour unchanged: the phase-1 tests of the loop
  (keys, timeout, close, one redraw per batch, suspend and resume) move
  with it or stay in `codeless-tui` and keep passing. A test that only
  needs the loop, not the terminal, moves to `codeless-core` and runs
  with a fake front end.
* Out of scope: the socket itself, jobs, events to subscribers.

## Acceptance criteria

- [ ] The loop lives in `codeless-core`; `codeless-tui` has no loop of
      its own, only the front-end implementations.
- [ ] `codeless-core`'s dependency tree has no `codeless-term`,
      `codeless-tui`, ratatui or crossterm (a test over `cargo
      metadata`, or the existing licence/dependency check).
- [ ] With a fake front end in `codeless-core`'s tests: a key event
      dispatches its binding; a command event's result reaches its
      reply channel; many events between two frames give one present;
      `session.close` ends the loop after the batch in hand; a pending
      key sequence runs its binding when the timeout elapses.
- [ ] A request line sent from a second thread gets the same response
      line `handle_line` gives for it; a batch line gets a batch
      response in order; a notification gets none and the loop goes on.
- [ ] A line that runs `session.close` still gets its response before
      the loop ends.
- [ ] A dropped reply receiver does not stop the loop.
- [ ] Every phase-1 test passes unchanged in what it checks:
      `cargo xtask ci`, including the pseudo-terminal tests of the
      viewer (suspend, resize, redraw).

## Execution notes

* **Crates:** codeless-core (the loop, the front-end trait, the line
  event), codeless-tui (implements the trait), codeless (wiring).
* **Commands:** none.
* **Depends on:** core/milestone-1. First story of the milestone: the
  others build on the loop where it now lives.
* **Model:** opus. A move across crates under the hard rules, with the
  pseudo-terminal tests as the safety net.
