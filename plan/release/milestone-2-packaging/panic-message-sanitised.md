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
* **Settled 2026-12-13 (orchestrator's default, security first; to
  reverse if Andreas wants):** while the terminal is entered, a panic on
  a thread other than the one that entered it writes nothing to the
  terminal. Its message (thread name, location, payload) is kept,
  sanitised as a line of text by the project's one rule for text shown
  on one row (sanitise-line: no C0/C1 controls, ESC, BEL, DEL, no tag
  characters), and printed to stderr after the terminal is left, when
  the viewer exits; if more than one, all of them, in order. A panic
  outside an entered terminal, or on the thread that entered it, keeps
  today's behaviour (restore, then the message), but the message is
  sanitised too.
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

## As built

* **Where messages go.** `pathlamp-term`'s panic hook writes every
  panic message itself, built from the `PanicHookInfo` (`thread 'NAME'
  panicked at FILE:LINE:COLUMN:`, then the payload, then a backtrace
  when `RUST_BACKTRACE` asks for one), each line passed through
  `sanitise_line` (new module `crates/pathlamp-term/src/panics.rs`;
  `pathlamp-term` now depends on `pathlamp-text`). While the terminal
  is entered, a panic on another thread than the one that entered
  writes nothing: its message is kept in a list. The one restore
  routine (`lifecycle::restore`) writes the kept messages, in order, to
  standard error right after raw mode is off, so they come after the
  restore's escapes on every give-back: `leave`, the entering thread's
  panic, `SIGTERM`/`SIGHUP`, and a suspend (Ctrl-Z, where they appear
  in the shell). Any other panic (the entering thread's, or one while
  not entered) writes the kept messages, then its own, at once. A panic
  while another thread holds the lifecycle lock (switching modes) is
  kept, the safe side. Messages still kept when the process ends
  without leaving are lost, never written raw.
* **How the hooks chain now: they do not.** The hook (installed once,
  by the first `enter` or the first `lifecycle::on_panic`) replaces the
  hook before it and never calls it, since the chain would end at the
  default hook, which writes the payload raw. Code that must run on a
  panic registers with the new `lifecycle::on_panic(cleanup)`; every
  registered cleanup runs on every panic, after the restore and before
  the message. The viewer's `guard_removal`
  (`crates/pathlamp/src/viewer.rs`) no longer sets a hook: it registers
  its socket removal (main thread only) through `on_panic`, as it
  already did for signals through `on_signal_exit`.
* **Side effect in tests:** the hook writes to standard error directly,
  not through libtest's capture, so a test binary that installs it
  (the viewer's two panic tests) shows the intended panics' messages in
  the test output.
