# A test program that dies says how, and the one on macOS is explained

As the maintainer
I want to know why a test program ended in the middle
so that a crash of pathlamp on macOS is not taken for noise.

## Refinement

* **Found 2026-12-24** in GitHub's scheduled run 51575611976 (`bbc6ea02`, macOS
  arm64): `crates/pathlamp-tui/tests/digits_in_text.rs` printed three tests as ok
  and nothing of the fourth, the property `the_prompt_line_is_the_keys_typed`, no
  result and no panic: the program died. It passed in the four other macOS runs of
  that day (one arm64, three Intel). The code is that of 0.1.0.
* `cargo xtask ci` does not say how the program ended (`xtask/src/runner.rs`): a
  signal, which one, or an exit status.
* The property opens a viewer up to 256 times in one process and drops it. To look
  at: threads and jobs still running when it is dropped, the tree-sitter parsers
  (C), the file watcher, a stack that overflows on a thread with a small one
  (macOS gives 512 KiB), the end of the process with threads alive.

* **Tried the same day** (run 51624846751, four at a time for 25 minutes, 256 cases
  each): 208 runs on `macos-latest` (arm64) and 104 on `macos-26-intel`, none
  died. The program ran beside other test programs when it did: memory, or a kill
  from outside, is possible. So the first criterion comes first.

* **Settled 2026-12-26 for the first criterion:**
  * One line names the program, how it ended (`signal 6 (SIGABRT)`, `exit status 3`) and the tests without a
    result: those of `--list` that have no result line, at most ten and then "and N more"; an ignored
    test is not named. It comes for a signal at any time, also after the result line (then it says that every
    test had its result), and for an end without a result line, whatever the status: 0 is a failure then.
  * An ordinary failure prints what it did. Doc tests are left out of the rule about the result line: when
    they do not compile there is none, and rustdoc says why.
  * In `red` the line comes with either verdict; dying alone proves nothing.
  * `stress` is as it was: cargo says there how a program ended, though not which test, and an exit with
    status 0 is not seen. The full suite sees that one.

## Acceptance criteria

- [x] When a test program ends by a signal or without a result, `ci` and `red` say
      so, with the signal or the status, and the test that was running.
- [ ] The property is run some thousand times on macOS arm64 in CI: the crash is
      found and corrected, or the story says what was tried.

## Execution notes

* **Crates:** xtask; then what the cause is in. **Split roles** (P100).
* **Points:** 3. **Model:** opus.

**As built (first criterion):** `xtask/src/died.rs` judges how a program ended; `runner.rs` lists the tests without a result.

**Verified 2026-12-26:** full `ci`: passed at 5278ce08 at the first try, 461 s. The second criterion waits for runs on GitHub.
