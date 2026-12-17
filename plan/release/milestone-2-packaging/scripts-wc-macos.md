# The search-tree example counts files the same way on macOS

As a reader copying the scripting guide's examples on macOS
I want the example's output to be what the guide shows
so that the guide's example works where I am.

## Refinement

* **Found 2026-12-17** by GitHub run 50014536856 on `main` (a2358711),
  job `macos`: `cargo xtask scripts` `search-tree` printed
  `files:        2` against the expected `files: 2`. macOS's `wc -l`
  pads its number; the example in `docs/scripting-guide.md` (about line
  328) printed it as it came.
* **Fix:** the count goes through shell arithmetic, `$(( ... ))`, which
  drops the padding, with a comment saying why.

## Acceptance criteria

- [x] The example prints the same on Linux (`cargo xtask scripts`
      passes) and on macOS (red: run 50014536856's macOS job).
- [ ] `cargo xtask scripts` passes in the `macos` job.

## Execution notes

* **Crates:** none (docs). **Points:** 1. **Model:** opus (the orchestrator, in place).
