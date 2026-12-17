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

- [x] The three tests and `user_foreground`'s five pass in the `macos` job; a harness change is
      covered by a harness test that runs on Linux too.

## Execution notes

* **Crates:** pathlamp-ptytest, maybe pathlamp-platform (tty).
  **Points:** 5 (3 before `user_foreground` moved here). **Model:** opus.

## As built (2026-12-16)

* **user_foreground (a product bug on macOS):** `wait_readable`
  (`pathlamp-platform` tty) used `poll()`, which macOS answers with
  `POLLNVAL` for `/dev/tty`; the input thread then sat in a blocking
  read holding the pause lock, and the handover to a foreground
  command waited for the next key. Now `select()` on every Unix
  (an error for a descriptor at or above `FD_SETSIZE`). A PTY test on
  Linux; the fixture says whether the program started, on failure.
* **Concurrent harnesses:** `portable-pty`'s `openpty` is called under
  the harness's spawn lock (`ptsname` on macOS is not thread-safe;
  "-6" is no errno).
* **file_list:** an entry's path under the macOS `TMPDIR` wraps at 80
  columns, so `j` moved within it; the test runs 240 wide.
* **toc and the screen-comparing tui tests** (back_forward,
  code_line_numbers, mouse_key, pane_filter, record, search_clear_keys,
  user_output_status, mouse_common): a late FSEvents report reloaded
  the file and the status said "reloaded"; they install a watcher that
  reports nothing (`tests/no_watch`). The product side is release 2's
  reload-unchanged-quiet.
* Causes 1 and 2 are likely, 3 and 4 confirmed; merged after
  `ci --affected`, ticked once the `macos` job passes.

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the macos job. Ticked.
