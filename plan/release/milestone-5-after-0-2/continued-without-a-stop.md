# A continue without a stop leaves the shell's screen as it was

As a reader in zellij
I want my shell's lines back when pathlamp ends
so that nothing I had there is lost.

## Refinement

* **Found 2026-12-26** by the test writer of picture-output (markdown 6), seen in zellij 0.45.1 under
  Xvfb; not in kitty. Older. A `SIGCONT` that comes without a suspend of ours (a `kill -CONT`, or a stop
  with `SIGSTOP`) makes pathlamp take the terminal over again, which writes the entry of the alternate
  screen (`CSI ? 1049 h`) while it is on that screen already. zellij then keeps the viewer's screen as the
  shell's: after quitting, a row of the viewer stands in place of the shell's lines.
* The take-over sets every mode again on purpose: after a stop the shell has set its own
  (`take_over` in `crates/pathlamp-term/src/lifecycle.rs`). After a `SIGSTOP` nobody left the
  alternate screen for us, so entering it once more is what must not happen then.
* picture-output deletes the pictures before that second entry; this story may make that needless.

## Acceptance criteria

- [ ] After a `SIGCONT` that no suspend of ours came before, the entry of the alternate screen is not
      written a second time without the leave between (PTY test on the bytes); raw mode, the mouse,
      the paste mode and the whole screen are there again.
- [ ] Ctrl-Z and `fg`, and a stop by `SIGTSTP`, write what they write now.
- [ ] Looked at in zellij: the shell's lines are there after quitting.

## Execution notes

* **Crates:** pathlamp-term. **Split roles** (P100). After picture-output, which changes the same
  function.
* **Points:** 2. **Model:** opus.
