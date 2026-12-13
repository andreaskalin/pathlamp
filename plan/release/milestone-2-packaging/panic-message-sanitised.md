# A thread's panic never writes raw text into the running screen

As a reader whose viewer hits a bug in a background job
I want the viewer's screen never to be written over raw
so that no file content reaches my terminal unsanitised.

## Refinement

* **Found 2026-12-12** by the review of the day's merges, in
  [panic-hook-terminal](panic-hook-terminal.md) (merged that day):
  `restore_on_panic` (`crates/pathlamp-term/src/lifecycle.rs`) leaves
  the terminal entered for a panic on another thread, as that story
  wanted, but still calls the previous hook, and so does the viewer's
  `guard_removal`. The default hook writes "thread '…' panicked at …:
  msg" to stderr, which is the terminal, raw and on the alternate
  screen; nothing repaints over it. A panic message can quote data (a
  str slice panic quotes up to 256 bytes of the string), so a job
  panicking on file content could write that content's escape
  sequences raw: against the hard rule that file content is sanitised
  before it reaches the terminal.
* **To settle in the plan:** for a panic on a thread that did not
  enter the terminal, the message goes elsewhere (a log file, the
  job's error, the status line through the job's result) and never to
  the terminal raw; or it is sanitised before it is written. Security
  first: the default is never raw.
* **Split roles: yes** (sanitising). **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] A panic on a worker thread whose message holds ESC, BEL and C1
      bytes writes none of them to the terminal while it is entered
      (red before the fix).
- [ ] Where the message goes instead is documented and tested.
- [ ] A main-thread panic still restores the terminal and prints its
      message after, as today.

## Execution notes

* **Files:** `crates/pathlamp-term/src/lifecycle.rs`, the viewer's
  panic hook in `crates/pathlamp`.
* **Depends on:** panic-hook-terminal (merged).
