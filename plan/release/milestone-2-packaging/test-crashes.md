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

- [x] The cause is named, with evidence (a core, a backtrace, or a
      reproduction): a faulty CPU core, from the kernel log (Findings).
- [x] With CPUs 8 and 9 offline (Andreas, from 2026-10-18) or the
      processor replaced, `cargo xtask ci` five times in a row and one
      cargo-mutants baseline pass with no crash.

Changed on 2026-10-18 (Andreas): the cause is the hardware, so there
is no code fix and no reproduction to fix; the criterion "the fix is
in" is replaced by the runs above. The hardware itself (diagnostic
in Windows, a replacement under warranty) is Andreas's, outside the
plan.

## Execution notes

* **Crates:** unknown until found.
* **Model:** opus.
* **Points:** 5.
* **Split roles:** if the fix touches the main loop, yes.

## Findings (2026-10-18)

**Cause: a faulty CPU core, not the code.** The kernel logs every
crash of a user process (`journalctl -k -b <boot>`, lines with
`segfault at` or `traps:`). Every boot since 2026-09-30 was searched.
Since 2026-10-05 the kernel logged 18 crashes of codeless binaries
with a CPU named, and **all 18 ran on CPU 8 or 9**, the two threads
of one physical core ("core 16"). The machine has 32 logical CPUs.
The crashes include every sighting above, the `codeless` binary
itself (2026-10-17, twice), several property-test binaries that were
never reported (`blank_rows_property`, `mouse_select_robust`,
`column_motions_property`, `symbol_properties`, `sel_get_and_sel`,
`writing_binding`), and one more on 2026-10-18 during this work
(`column_scroll_property`, CPU 9, in the orchestrator's run on
`main`). Excerpts:

```
okt 13 17:18:11 a_drag_between_[36237]: segfault at 0 ip 0000000000000000 ... in mouse_select_property-… likely on CPU 8 (core 16, socket 0)
okt 14 10:27:48 the_index_of_a_[2358733]: segfault at 1660445078 ip 0000001660445078 ... in sym_index-… likely on CPU 8 (core 16, socket 0)
okt 17 16:34:59 the_symbols_a_j[3254153]: segfault at 73 ip 00005d06fa6e72d0 ... in source_outline_props-… likely on CPU 8 (core 16, socket 0)
okt 17 17:15:42 traps: one_candidate_r[3579454] trap int3 ip:63c96207bdc0 ... in sym_definition_limits-…
okt 18 09:17:44 the_cursor_s_ce[2423032]: segfault at f0 ip 00000000000000f0 ... in column_scroll_property-… likely on CPU 9 (core 16, socket 0)
```

(`traps:` lines, the general protection faults and the SIGTRAP, name
no CPU.)

Why this points at the hardware:

* *Where.* The CPU is an Intel Core i9-13900K (microcode 0x133, BIOS
  3001 of 2025-03-07). CPUs 8–11 are its two "favoured" cores, which
  boost to 5.8 GHz; the others reach 5.5 (performance cores) or
  4.3 GHz. The scheduler prefers favoured cores for light work, so
  they run more of the tests. But the other favoured core (CPUs 10
  and 11) never crashed: if a crash were equally likely on either
  favoured core, 18 of 18 on the same one would happen about once in
  260 000 times. 13th- and 14th-generation Core i9 processors are
  known to wear out at high boost clocks (Intel's "Vmin shift"
  instability), on exactly these cores; a microcode update stops
  further wear but does not repair it.
* *What.* The crashes are not one fault in one place. Most jump to
  an address that is not code (`ip` equals the faulting address:
  0x0, 0xf0, 0x2710, a heap or stack address), others are general
  protection faults or an `int3` (the padding between functions, so
  SIGTRAP), in different binaries, threads and functions. A stack
  overflow in Rust prints "has overflowed its stack"; none did.
* *When.* Only in full runs, never under heavy load: a lightly loaded
  machine lets one core boost to 5.8 GHz, a loaded one does not.
  This is why the earlier hunt (32 copies at a time, load about 290,
  1 584 runs) found nothing.

What was tried, none of which crashed (diagnostic handler for
SIGSEGV/SIGTRAP/SIGILL preloaded into every run, not in the code):

* the four sighted binaries, 12 at a time, 10 minutes: 510 runs;
* all 385 test binaries of the workspace, 10 at a time, 20 minutes;
* the eight crashing property and index binaries pinned with
  `taskset` to CPU 8, 9, 10 and 11, 15 minutes (46 runs each), then
  to CPU 8 and CPU 10 only, 20 minutes (98 and 103 runs). The other
  agents kept the machine busy, so the pinned cores ran at 5.2 to
  5.5 GHz, not 5.8.

So the cause rests on the kernel's record (18 of 18), not on a crash
reproduced on demand. No code was changed, and there is no red test:
no test can fail deterministically on a fault in the processor.

Other suspects looked at and ruled out as the explanation: the
signal handlers (signal-hook's, which only write to a pipe), `unsafe`
in the workspace (libc calls with plain arguments), `set_var` (not
called), detached job workers at process exit (Rust frees nothing at
exit), and the shared dependencies (no C code; the crashes are not in
one dependency).

**For Andreas (human dependency, ⚠️).** Nothing in the code can fix
this. Options, his to choose:

* Run Intel's Processor Diagnostic Tool, and check the board's BIOS
  for a newer version and for "Intel default settings".
* Ask for a replacement: Intel extended the warranty of affected
  13th- and 14th-generation processors.
* Until then, take the two threads of that core offline (needs root,
  so Andreas runs it; it lasts until the next boot):
  `echo 0 | sudo tee /sys/devices/system/cpu/cpu8/online /sys/devices/system/cpu/cpu9/online`.
  Or run a check without them: `taskset -c 0-7,10-31 cargo xtask ci`.

Seen in passing, not part of this story: `source_outline_props`
never removes its scratch directory
(`$TMPDIR/codeless-source-outline-props-<pid>`), so every run leaves
one behind.

## Verified (2026-10-18, the orchestrator)

With CPUs 8 and 9 offline: `cargo xtask ci` five times in a row on
e133d94, all passed (407 test binaries each, no crash); the markdown 5
cargo-mutants baseline on the same commit passed. The machine itself
is Andreas's (keeping the core offline, a replacement under
warranty).
