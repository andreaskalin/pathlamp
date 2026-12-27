# The format check does not grow out of a Windows command line

As a developer on Windows
I want `cargo xtask fmt` to work however many tests there are
so that a new test file never breaks it.

## Refinement

* **Found 2026-12-24:** `cargo fmt -p <package>` hands rustfmt one path for each
  target, and pathlamp-tui, with a test program for each file, is at 20,400
  characters; Windows takes 32,767. `no_fmt_run_nears_the_windows_command_line_limit`
  (`xtask/src/main.rs`) stood at 20,000 and was raised to 28,000: some 100 test
  files more, a few weeks at the present rate.
* Direction: rustfmt called by `xtask` itself, with the targets' paths in parts of a
  bounded length, the edition of the package and the workspace's `rustfmt.toml`.

## Acceptance criteria

- [x] No command line of the check is longer than a fixed bound, whatever the number
      of targets; a file that is not formatted is still found, in any part.
- [x] The result is that of `cargo fmt --check` on the workspace.

## Execution notes

* **Crates:** xtask. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.

**As built:** `xtask/src/fmt.rs` calls rustfmt with the files of all targets in runs of at most 16,000 characters.

**Verified 2026-12-27:** by the session of 0.4 (`red` proven) and in the `ci` at b49e7230.
