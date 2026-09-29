# Pseudo-terminal test harness

As an implementer of a later story
I want to run the real codeless binary inside a pseudo-terminal and
inspect what it draws
so that lifecycle, resize, suspend and query behaviour are tested
end to end instead of asserted from reading the code.

## Refinement

* New development-only crate `codeless-ptytest`. It is not part of the
  default build graph shipped to users; it depends on `portable-pty`
  0.9.0 (MIT) to spawn the child and `vt100` 0.16.2 (MIT) to model the
  resulting screen, per the stack table and research section 9.
* `Harness::spawn(bin, args, size, env)` starts the real `codeless`
  binary in a PTY at a fixed size with an explicit environment
  (`TERM`, `COLORTERM`, `LANG=C.UTF-8`, `TZ=UTC`, `HOME` pointed at a
  temp directory). Nothing is inherited from the test process's own
  environment.
* `Harness::send_keys(text)` and `send_raw(bytes)` write to the PTY
  master; `Harness::resize(cols, rows)` calls the PTY resize and
  expects the child to see SIGWINCH; `Harness::signal(sig)` sends a
  signal to the child process (used by the suspend story for SIGTSTP
  and SIGCONT).
* `Harness::screen()` feeds all bytes seen so far through a `vt100`
  parser and returns a snapshot (cell text and, later, attributes) fit
  for `insta` comparison.
* `Harness::wait_for(predicate, timeout)` polls the screen against a
  closure and returns once it matches or the timeout elapses. This is
  the only supported way to synchronise with the child; the harness
  has no sleep-based helper, so a story that needs one is using the
  harness wrong.
* Determinism rules from research section 9 are enforced by the
  harness itself, not left to each caller: fixed size is mandatory at
  construction, `--no-query` is passed unless a test explicitly wants
  query behaviour (in which case it must answer DA1 itself), and a
  fragmented-input helper feeds a byte string to the PTY one byte at a
  time with a small delay, for testing escape-sequence reassembly.
* Out of scope: a byte-exact terminal emulator (mouse rendering,
  sixel, true colour compositing). `vt100` is the accepted model; if a
  later story needs more fidelity, that is a new decision, not a
  silent upgrade here.

## Acceptance criteria

- [ ] `Harness::spawn` starts `codeless --help` and `screen()` shows
      the expected first line within the timeout.
- [ ] `send_keys` followed by `wait_for` observes a key's effect on
      the modelled screen without any `sleep` in the test.
- [ ] `resize` changes the reported terminal size inside the child
      (verified through a probe command) and the harness does not
      hang if the child never redraws.
- [ ] `signal(SIGTSTP)` is delivered to the child process and
      `signal(SIGCONT)` resumes it; both are observable through
      `wait_for`.
- [ ] The byte-at-a-time helper reassembles a split CSI sequence
      identically to sending it whole.
- [ ] Two harness runs with the same script produce byte-identical
      `screen()` snapshots (no wall-clock or PID leakage into output).

## Execution notes

* **Crates:** codeless-ptytest.
* **Commands:** none.
* **Depends on:** none.
* **Model:** opus.
