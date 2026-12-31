# The advice for a dropped copy is right on a Mac over ssh

As a reader in a VTE terminal who has logged in on a Mac with ssh
I want to be told a way to copy that reaches my own clipboard
so that I do not set an option that fills the clipboard of the Mac.

## Refinement

* **Found 2026-12-27** by the job `macos` of GitHub run 52099653144: three tests of `crates/pathlamp/tests/vte_copy.rs` fail there,
  `auto_over_ssh_is_refused_in_a_vte_terminal_told_by_its_reply`, `with_no_display_the_status_line_says_shift` and
  `with_no_display_the_way_out_is_the_mouse_with_shift`. They came with copy-refused-in-vte and had never run on a Mac.
* `no_osc52` (`crates/pathlamp/src/clip_commands.rs`) advises `clipboard=native` wherever `native_possible` says yes, and on macOS and
  Windows that is always. Two different things follow:
  * Over ssh the native program there writes the clipboard of the machine that is logged in to, not the reader's. The advice is wrong:
    a fault of pathlamp, and the first two tests are right.
  * Without ssh and without `DISPLAY` a Mac does have a clipboard, and the advice is right. The third test is wrong on a Mac.
* **Settled 2026-12-27:** on macOS and Windows a session over ssh (`SSH_CONNECTION` or `SSH_TTY`) is told to use Shift and the mouse. On other
  systems it stays as it is: a display over ssh is a forwarded one, and the native program reaches the reader's clipboard. What
  `auto` picks does not change, nor does `clipboard=native` when the reader has set it.

## Acceptance criteria

- [x] For each system, with and without ssh and a display, a test that runs on any machine says which advice is given.
- [x] The tests of `vte_copy.rs` pass on Linux and on a Mac; the one without a display expects `clipboard=native` on a Mac.

## Execution notes

* **Crates:** pathlamp, pathlamp-platform (the decision is a function of `Signals`, so that Linux can test the Mac's). **Split roles** (P100).
* **Points:** 1. **Model:** opus writes the tests, sonnet implements.

**Verified 2026-12-27:** 1 red commit proven (2 tests) for all three systems, on Linux. To be ticked when the job `macos` of CI has passed. Full `ci` of the five joined (10daff0e): passed, 12,811 tests.

**Ticked 2026-12-31:** the 20 tests of `vte_copy.rs` pass in the job `macos` of run 52744429193 (12-30), which is green, and in the Linux jobs.
