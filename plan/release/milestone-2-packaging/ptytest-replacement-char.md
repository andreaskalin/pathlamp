# The terminal tests' screen model draws U+FFFD

As a maintainer
I want the PTY harness's screen model to give U+FFFD one column, as
real terminals do
so that a test of a sanitised line does not fail on a stale cell that
no terminal shows.

## Refinement

* **Found 2026-12-09** during temp-dirs-binary: with a temp directory
  path of 18 characters (`TMPDIR=$(mktemp -d /tmp/ctd-bin2.XXXX)`),
  `crates/codeless/tests/external_policy.rs`
  `a_hostile_url_in_the_ask_prompt_is_shown_clean_and_refused_on_yes`
  fails every time: the status row reads
  `copy https://evil.example/ab? yU/n`, the stray letter changing per
  run. Other lengths pass; the `csi` case failed once at another.
* **Cause** (found by an investigation, not yet in code):
  `codeless-ptytest` models the screen with `vt100` 0.16.2, whose
  `print()` (`perform.rs:35`) hands `'\u{fffd}'` to `unhandled_char`
  and neither draws it nor moves the cursor. The sanitiser's U+FFFD
  (one column in ratatui, the client and real terminals) is lost, the
  rest of the run lands one column left, and where the client's frame
  diff skipped an unchanged cell (the `/` of the old status row's
  path) the model keeps one stale cell. The viewer's output is right;
  no user sees this. Sanitising and the main loop are not involved.
* `crates/codeless/tests/viewer.rs` (around line 49, `UNSEEN`) and
  `crates/codeless/tests/stdin_streaming.rs` (around line 355) work
  around the same loss by removing U+FFFD from expected screens.
* **Fix direction:** in `codeless-ptytest`, where the output is fed
  to the parser (`state.parser.process`), give U+FFFD one column, for
  instance by replacing its bytes `EF BF BD` with a width-1 stand-in
  that the harness maps back to U+FFFD in `rows()`, keeping a sequence
  split across reads; or a `vt100` version that draws it, if one does.
  The workarounds above are then removed.
* **Before temp-dirs-guard:** that story runs the tests with a
  private temp directory, whose path length could hit this every
  time.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A `codeless-ptytest` test feeds `a\u{fffd}b` and then a cursor
      move over a partly unchanged row, and sees U+FFFD in its column
      and no stale cell (red before the fix).
- [ ] `external_policy.rs`'s hostile-URL tests pass with
      `TMPDIR=$(mktemp -d /tmp/ctd-bin2.XXXX)`, five runs.
- [ ] The `UNSEEN` workarounds in `viewer.rs` and
      `stdin_streaming.rs` are removed, their tests passing.

## Execution notes

* **Crates:** codeless-ptytest; codeless (tests only).
* **Depends on:** temp-dirs-binary and temp-dirs-rest merged (both
  touch these files).
