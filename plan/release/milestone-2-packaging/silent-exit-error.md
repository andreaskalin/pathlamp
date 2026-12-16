# An error that ends pathlamp is said

As a reader or script author
I want pathlamp to print why it stopped when it exits 1 on an error
so that a failure is never silent.

## Refinement

* **Found 2026-12-16** by term 5's windows-pipe: `pathlamp serve
  --headless` exited 1 on Windows with nothing on standard error (its
  SIGTERM listener is `Unsupported` there). `exit_code` in
  `crates/pathlamp/src/main.rs` turns every I/O error other than
  `BrokenPipe` into exit 1 without a word (`other.unwrap_or(1)`), in
  every mode.
* **Fix:** the error is printed as `pathlamp: <error>`, sanitised
  (file content must never reach the terminal raw; an error can carry
  a path), before exit 1. A broken pipe stays silent (P71). Modes that
  already printed their own message must not print it twice: check
  each mode's path to `exit_code`.

## Acceptance criteria

- [ ] An I/O error that ends any mode prints one line `pathlamp:
      <error>` on standard error and exits 1 (a black-box test through
      the binary, e.g. `pathlamp render` of a directory or of an
      unreadable file, whichever reaches `exit_code` today with no
      message).
- [ ] A broken pipe still exits 0 silently; no message is printed
      twice (tests for the modes that print their own).

## Execution notes

* **Crates:** pathlamp (main.rs). **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
