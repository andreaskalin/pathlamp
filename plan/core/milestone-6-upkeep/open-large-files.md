# A large file opens faster

As a reader of large files
I want the first frame of a 2 MiB file soon after that of a small one
so that size does not hold me up.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Opening a large file is slow.** About 20 ms a MiB in release
  (a 2 MiB markdown file 242 ms before its first frame), measured by
  release 1's startup-budget. The goal stays "a 2 MiB file's first
  frame within three times a 100 KiB file's" (P66 in
  `docs/decisions.md`); this story makes the open cheaper and turns
  that criterion into a passing test.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-markdown, pathlamp-core, pathlamp-tui.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** sonnet (see "Adjusted").

## Adjusted (2026-12-31, against the code)

* **Mostly done by others.** The stories large-file-parsed-beside-the-loop and large-file-read-again (release 5, P128) show a file over 256 KiB (`INLINE_BYTES`, `crates/pathlamp-core/src/format.rs:45`) as plain text at once and parse it in a job.
* **Seen.** Time from start to the first heading on the screen, release build, nine runs each, in a pty of 100 × 40. The machine was heavily loaded (load 82, falling), so only the last two, run after each other, say much:

  | File | Median | Fastest |
  |---|---|---|
  | 100 KiB markdown | 63 ms | 49 ms |
  | 2 MiB markdown | 75 ms | 48 ms |

  That is a factor of about 1.2; the goal was three (P66).
* What is slow after the first frame is filed in 0.7 already: exchange-in-scrolled-markdown, large-markdown-reload-beside-the-loop, page-down-in-a-large-markdown, long-list-measured.
* **Left:** nothing guards it. `crates/pathlamp/tests/startup_budget.rs` has a 2 MiB Rust file (l. 298), but no large markdown file, and the factor is printed, not checked.

Acceptance criteria (replace):

- [ ] `startup_budget.rs` measures the first frame of 2 MiB of markdown (`Fixture::markdown`, l. 121) and holds it to the same limit as the ordinary file.
- [ ] The factor to the ordinary file is printed. It is checked against three only in a release build, on medians, so that a loaded machine does not make a flaky test.

* **Crates:** pathlamp (test only; `--allow-none`). **Split roles:** no. **Points:** 1 (was 5). **Model:** sonnet (was opus).
