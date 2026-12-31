# A turn of the main loop that does too much names its command

As a maintainer
I want each turn's work measured, with the commands that ran in it
so that a command that holds the loop is known by name and not found by a reader.

## Refinement

* **Why** (2026-12-31): some 50 of the 443 stories of faults and platforms are about time or memory. The hard
  rule says that no command blocks the main loop for longer than a frame, and nothing but the author's care holds it.
* **Processor time of the loop's own thread, not time on the clock**: at a high load tests by the clock fail for
  nothing. Reading it is the system's matter and so belongs to pathlamp-platform; what a system without it gives is
  settled when the story is adjusted.
* Where: `Runtime::turn` in `crates/pathlamp-core/src/runtime.rs`, from the end of the wait to the end of the frame. A
  request that is dispatched without the runtime, as many tests do, is measured by the same means.
* For tests and for a look at a running viewer by a maintainer. Nothing in the user's view changes; a new command or
  field would be a contract and is asked for first.

## Acceptance criteria

- [ ] After a turn a test can read its processor time and the names of the commands and jobs' ends taken in it.
- [ ] A turn that waits (for the clock, a lock, a pipe) and one that works are told apart.
- [ ] With nobody asking, measuring costs a turn nothing that a budget test sees.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core
* **Depends on:** nothing
* **Points:** 3. **Model:** opus (the main loop)
