# The PTY harness on macOS

As a developer
I want the PTY harness to start terminals side by side and deliver
keys on macOS as on Linux
so that the terminal tests run there.

## Refinement

* Found in GitHub run 49739070710 (2026-12-16), job `macos`; sorted in [notes](notes.md), "GitHub run 49739070710".
* `harness.rs` `harnesses_spawn_concurrently_when_the_test_process_has_no_shell`:
  "failed to openpty: Unknown error: -6" from several threads at once
  (`portable-pty` on macOS; openpty is not thread-safe there, or a
  limit). `file_list.rs` `back_to_the_list_then_down_and_enter…`
  ("the cursor never reached b.txt", taken over by [macos](macos.md)
  on 2026-12-15) and `toc.rs` `collapsing_hides_the_descendants…`
  (a screen differs) may be key delivery or timing: read each before
  fixing.
* **Added 2026-12-16 from macos-short-temp-paths:** `user_foreground.rs`
  (5 tests) time out after 20 s on macOS after the key that starts a
  foreground program; not path length (they pass on Linux under a
  macOS-length `TMPDIR`). Suspect: foreground job control on the PTY
  (`tcsetpgrp`, the child's process group). A CI run with the
  program's stderr and exit status captured settles it.
* The macOS PTY ioctls on the master (macos.md's adjustment) are the
  suspect if keys or modes go astray.

## Acceptance criteria

- [ ] The three tests and `user_foreground`'s five pass in the `macos` job; a harness change is
      covered by a harness test that runs on Linux too.

## Execution notes

* **Crates:** pathlamp-ptytest, maybe pathlamp-platform (tty).
  **Points:** 5 (3 before `user_foreground` moved here). **Model:** opus.
