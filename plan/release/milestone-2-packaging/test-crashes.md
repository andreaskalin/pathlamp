# Test binaries that crash

As the maintainer
I want the test suite to stop crashing at random
so that a red run means a fault in the code and the mutation runs
can start.

Moved from the backlog on 2026-10-17 (Andreas: bugs are fixed before
the release). Sightings, each in a full `cargo xtask ci` or a mutants
baseline, never reproduced alone: SIGSEGV in `mouse_select_property`
(codeless-tui, 2026-10-13), `sym_index` (codeless-core, 2026-10-14 and
2026-10-17, the second a cargo-mutants baseline, which then tested no
mutants), `source_outline_props` (codeless-core, 2026-10-17, the whole
log kept: no "has overflowed its stack"); SIGTRAP in
`sym_definition_limits` (codeless-core, 2026-10-17). 20 runs alone of
`source_outline_props` on the branch and 20 on `main` passed.

## Refinement

* *Investigate first.* Common ground of the binaries: threads (jobs,
  highlighting workers, the index), a `Session` with a loop, the PTY
  harness in some. Nothing in the workspace calls `set_var`. Ways in:
  run all test binaries at once in a loop for a bounded time in the
  daytime (never overnight), with core files enabled (`ulimit -c
  unlimited`; gdb is not installed, so it is needed first, or
  `RUST_BACKTRACE` with a SIGSEGV handler in the test binaries only);
  check signal handlers the platform crate installs (SIGWINCH,
  SIGTSTP, SIGCHLD) for work that is not async-signal-safe; check
  `unsafe` in the workspace and in the dependencies the binaries share.
* *Then fix* what is found, under a test that crashed before the fix
  where one can be made.
* Bounded effort: if a day finds nothing, stop and report.

## Acceptance criteria

- [ ] The cause is named, with evidence (a core, a backtrace, or a
      reproduction).
- [ ] The fix is in, and the reproduction no longer crashes.
- [ ] `cargo xtask ci` five times in a row and one cargo-mutants
      baseline pass with no crash.

## Execution notes

* **Crates:** unknown until found.
* **Model:** opus.
* **Points:** 5.
* **Split roles:** if the fix touches the main loop, yes.
