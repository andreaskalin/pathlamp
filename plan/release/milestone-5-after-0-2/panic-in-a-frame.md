# A panic while a frame is drawn gives the terminal back

As a reader whose viewer has crashed
I want my shell back as it was, and to see why it ended
so that I need not reset the terminal blind.

## Refinement

* **Found 2026-12-26** by the review of picture-output (markdown 6); older. The thread that draws holds the
  terminal lock. When it panics inside the painting of a frame, the panic hook finds the lock held, by
  its own thread, and restores nothing: the terminal stays raw, on the alternate screen, with the mouse
  reported, and the message is never shown.
* `force_back` in `crates/pathlamp-term/src/lifecycle.rs` gives the terminal back past the lock already,
  for an end by a signal. The hook can tell that its own thread holds the lock, and do the same.

## Acceptance criteria

- [ ] A panic on the main thread inside a frame, and inside a turn of sending pictures, leaves the shell's
      screen, cooked mode, no picture, and the message on the main screen (PTY test).
- [ ] A panic on another thread while a frame is drawn changes nothing, as now.

## Execution notes

* **Crates:** pathlamp-term. **Split roles** (P100). After picture-output, which changes the same file.
* **Points:** 2. **Model:** opus.
