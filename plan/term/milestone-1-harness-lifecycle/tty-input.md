# Keys from the terminal when input is a pipe

As a keyboard user
I want my keystrokes to work even when codeless's standard input is
not the terminal
so that piping a file list or a generated document into codeless does
not silently disable the keyboard.

## Refinement

* codeless reads keys from the controlling terminal device
  (`/dev/tty` on Unix), never from standard input. Standard input is
  reserved for the document content when a caller pipes it in; the
  two must not be conflated.
* This matters specifically on macOS: `/dev/tty` cannot be polled with
  `kqueue` (crossterm issue #500, mio issue #1377, `[V]` issue
  titles), so a naive poll-based reader silently stops seeing keys
  when stdin is piped. crossterm's `use-dev-tty` feature exists to
  address this and must be enabled.
* A second, related macOS bug is recorded for awareness here and
  tested where it can actually be exercised: `poll(Duration::ZERO)`
  can incorrectly return false (crossterm issue #839, `[V]` issue
  title only; the underlying behaviour was not independently
  verified). This story records the caveat and adds a regression test
  once macOS CI exists; the macOS-specific harness run is milestone
  5's `macos` story, which is where this is actually exercised on the
  platform it affects.
* On Linux, the same `/dev/tty`-based reading path is used for
  consistency, even though the kqueue issue does not apply, so there
  is one implementation instead of a platform branch outside
  `codeless-platform`.
* Out of scope: reading keys when there is no controlling terminal at
  all (for example under `codeless serve --headless`); that mode has
  no terminal input in the first place and is unaffected by this
  story.

## Acceptance criteria

- [ ] Harness test: `echo body | codeless -` (document piped on
      stdin) still responds to a key sent through the PTY (for
      example `q` to quit), proving keys did not silently stop
      working.
- [ ] The key-reading code path opens `/dev/tty` directly rather than
      polling file descriptor 0, verified by a unit test on the
      platform abstraction (not a real terminal).
- [ ] A comment or doc-comment at the `use-dev-tty` call site records
      crossterm issues #500 and #839 and states that #839 is
      unverified pending the macOS CI story.
- [ ] Harness test: with stdin *not* piped (interactive), keys still
      work identically (no regression for the common case).

## Execution notes

* **Crates:** codeless-term, codeless-platform (tty).
* **Commands:** none.
* **Depends on:** lifecycle, pty-harness.
* **Model:** sonnet.
