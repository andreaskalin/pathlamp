# Mouse modes

As a reader
I want mouse reporting to turn on when codeless starts and off again
whenever it exits, however it exits
so that clicking and scrolling work inside codeless without ever
leaving my terminal stuck reporting mouse events after I quit.

## Refinement

* Request SGR mouse modes 1000 (click), 1002 (click-and-drag) and 1006
  (SGR extended coordinates) only, writing the escape sequences
  directly (`CSI ?1000h`, `CSI ?1002h`, `CSI ?1006h`). Do not use
  crossterm's `EnableMouseCapture`: it also enables mode 1003
  (any-motion reporting), which sends an event on every pixel of
  mouse movement and floods slow links such as et or mosh with no
  benefit to a reader who only clicks, drags and scrolls.
* Command `term.mouse enabled=true|false` (layer 1/2) turns mouse
  reporting on or off and reports the current state; called with no
  `enabled` parameter it just reports the current state without
  changing it. This story is the command's owner and defines its
  signature; it is the single place that writes or clears the three
  mode sequences, consistent with "only `codeless-term` writes escape
  sequences".
* Mouse reporting is disabled on every exit path: quit, panic, SIGTERM,
  SIGHUP and suspend all clear the three modes as part of the same
  restore routine `lifecycle` already established — this story adds
  mouse mode clearing to that routine rather than inventing a second
  one.
* `--mouse=never` on the CLI and a matching configuration option
  disable mouse reporting entirely for the session; when set, `enter()`
  never requests the modes in the first place.
* Out of scope: parsing the SGR mouse byte stream into click/drag/wheel
  events (`mouse-events`) and the runtime on/off toggle while codeless
  is already running (`mouse-release`); this story only owns turning
  the terminal modes on at start and off on every exit.

## Acceptance criteria

- [x] Harness test: on start, exactly `CSI ?1000h`, `CSI ?1002h` and
      `CSI ?1006h` are written, and no `CSI ?1003h`.
- [x] Harness test: after `q`, the three modes are cleared
      (`CSI ?1000l ?1002l ?1006l`, in any correct form), verified on
      the bytes sent.
- [x] Harness test: after `kill -TERM` and after a forced panic, the
      same clearing happens (reusing `lifecycle`'s restore path).
- [x] `--mouse=never` results in no mouse mode sequences being written
      at all, verified by the harness.
- [x] `term.mouse` is reachable through `codeless ctl term.mouse` and
      reports whether mouse reporting is currently on.
- [x] `codeless ctl term.mouse enabled=false` turns mouse reporting
      off and reports the new state.

## Execution notes

* **Crates:** codeless-term, codeless-core (command
  registration).
* **Commands:** term.mouse.
* **Depends on:** term/milestone-1.
* **Model:** sonnet.
