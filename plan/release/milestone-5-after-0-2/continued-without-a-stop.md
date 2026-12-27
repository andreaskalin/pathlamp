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

* **From the review of panic-in-a-frame, 2026-12-26** (some 9000 runs in PTYs), in the same functions, all older:
  * Such a `SIGCONT` also pushes the title once more on the terminal's stack; the end takes one off.
  * A terminal that takes no output for two seconds, a resume and the end by a panic or a signal at once: the
    resume writes on after the terminal was forced back. Its clear wipes the message, or the mouse stays
    reported. `take_over`, `mouse::write` and `resume` write to `io::stdout()` and not through `UntilTheEnd`.
  * Under a rain of `SIGTSTP` and `SIGCONT` about one run in several hundred went on running and stayed
    suspended for good, without a lock held. The cause is not known.
  * Accepted: a message of another thread that panics while the main thread unwinds from its own may be lost.

* **Settled 2026-12-26, after the tests:**
  * On a continue without a suspend before it the terminal is given back and taken again: the leave of the
    alternate screen, then the entry, the title popped and then pushed. That is right whichever screen the
    shell left behind, and the pictures are deleted and shown again as now. Raw mode is set before the first
    byte, as now.
  * The run that stayed suspended: a stop signal discards a `SIGCONT` that is pending (POSIX), also when it is
    caught. A `SIGTSTP` just after the continue finds `suspended`, takes the stop to be on its way, and
    returns; nobody takes the terminal again. It stops the process again in that case.
  * A resume that fails before it has the terminal leaves the state as suspended, so that the next one tries.
  * In place, without the alternate screen, a continue draws the frame once more below, as now.

* **From the review, 2026-12-26,** older and left as they are, each very rare: Ctrl-Z in the instant that the
  terminal is cooked again makes the kernel throw away what the terminal has not read, so the whole give-back
  can be lost (3 of 1008 rapid runs); a `SIGTSTP` sent to the whole group under `git commit` needs `fg` twice
  (a typed Ctrl-Z does not); so does a bare `SIGSTOP` while the editor runs.

## Acceptance criteria

- [x] After a `SIGCONT` that no suspend of ours came before, the entry of the alternate screen is not
      written a second time without the leave between (PTY test on the bytes); raw mode, the mouse,
      the paste mode and the whole screen are there again.
- [x] Ctrl-Z and `fg`, and a stop by `SIGTSTP`, write what they write now.
- [x] The title is pushed once for each take-over that a leave or a suspend came before.
- [x] After a forced give-back nothing of a resume is written.
- [x] The run that stays suspended is found and mended, or the story says what was tried.
- [ ] Looked at in zellij: the shell's lines are there after quitting.

## Execution notes

* **Crates:** pathlamp-term. **Split roles** (P100). After picture-output, which changes the same
  function.
* **Points:** 3. **Model:** opus.

**As built:** A continue without a suspend gives the modes back and takes them again (`undo_to_take_again` in `lifecycle.rs`). The state is locked across the stop, and `signals::stopped_since_tstp` tells an old `SIGTSTP` from a new one; `stop_process_group` returns only once the stop has taken effect.

**Verified 2026-12-27:** 7 red commits proven. Random stops and continues: 42 of 2,560 runs stayed suspended before, none of some 15,000 after. Opus review: about 20,000 runs in bash and dash, Ctrl-Z and `fg` byte for byte as before; its three findings are mended. Full `ci` of the batch at b49e7230 (1,131 test programs), with 0.4's fmt-in-parts; the first run had failed on a test of the send key that did not count a pause, which is mended.
