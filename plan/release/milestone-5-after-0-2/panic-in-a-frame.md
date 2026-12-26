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

* **Settled 2026-12-26, after the first tests:** the same when the main thread panics while ANOTHER thread
  holds the lock (a resume on the signal thread): the hook waits at most a second for it, then gives the
  terminal back past it; today the process ends with the terminal taken over and the message lost. After a
  panic in a frame the terminal counts as not entered: nobody draws on it or gives it back again. It is
  given back before the registered clean-ups run, so that one that panics leaves a usable terminal.

## Acceptance criteria

- [x] A panic on the main thread inside a frame, and inside a turn of sending pictures, leaves the shell's
      screen, cooked mode, no picture, and the message on the main screen (PTY test).
- [x] A panic on another thread while a frame is drawn changes nothing, as now.
- [x] A panic on the main thread while another thread holds the lock, let go in time or never, does the same.

## Execution notes

* **Crates:** pathlamp-term. **Split roles** (P100). After picture-output, which changes the same file.
* **Points:** 2. **Model:** opus.

**As built:** `Locked` in `lifecycle.rs` knows which thread holds the lock; a panic gives the terminal back past it, by the way an end by a signal goes. After that nobody has the terminal.

**Verified 2026-12-26:** Opus review: some 9000 runs in PTYs with random signals, no regression; one older fault (a panic beside a suspend) mended, the others are in continued-without-a-stop. Not run on Windows. Full `ci` with nine other stories: passed at 5278ce08 at the first try, 461 s.
