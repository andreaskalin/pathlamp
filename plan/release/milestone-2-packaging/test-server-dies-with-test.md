# A test's server dies with its test

As the orchestrator
I want every `pathlamp serve` a test starts to end when the test
process ends, also when it is killed
so that a mutants run or a killed test leaves nothing running.

## Refinement

* **Found 2026-12-15** in code 6's mutants run: 25 orphaned
  `pathlamp serve --headless --session t1` processes (parent init),
  each at 95 % of a CPU, some for seven hours. They were left by
  mutants whose tests cargo-mutants killed on timeout; a mutant that
  breaks the server's exit spins. They took the load to 33, slowed every
  timing of the day and made a budget test fail. They ignored SIGTERM;
  the orchestrator stopped them by PID with SIGKILL, and a reaper ran
  for the rest of the day.
* Tests start the binary through `crates/pathlamp/tests/common`. On
  Linux a child can ask to be killed when its parent dies
  (`PR_SET_PDEATHSIG`); elsewhere the test can put the server in its
  own process group and kill it on drop. Platform code belongs in
  `pathlamp-platform` (hard rule), or in the test helper only.
* **Adjust before dispatch:** which helpers start servers, and whether
  the server itself should exit when its client and stdin are gone.

## Adjusted (2026-12-15)

* **Where servers start.** Every test file under
  `crates/pathlamp/tests/` that starts `pathlamp serve` builds the
  command with `common::pathlamp()` or `common::command(..)`, and both
  go through `common::isolate`. One change there reaches all of them,
  and every other program those tests start. Programs started in a
  pseudo-terminal by `pathlamp-ptytest` (viewers, through
  `portable_pty`) do not go through it. When the test process dies,
  their terminal hangs up and they get SIGHUP, so they are left out.
  So is the private tmux server of `mux_smoke.rs`, which `tmux`
  itself detaches.
* **Mechanism: `PR_SET_PDEATHSIG` with SIGKILL**, set between fork and
  exec by a new `pathlamp_platform::spawn::die_with_parent(&mut
  Command)`. It does this on Linux and nothing elsewhere. It uses
  `libc`, which `pathlamp-platform` already has (no C code; it also
  builds without default features), and the `cfg` stays in the
  platform crate. After the request the child checks `getppid()`
  against the starter's id and exits if the starter has already died.
  SIGKILL, because the orphans ignored SIGTERM.
  * Why not a process group killed on drop: a SIGKILLed test runs no
    `Drop`, so it would not meet criterion 1.
  * Why the server does not exit by itself when its parent or stdin
    goes: `serve --headless` is meant to outlive the shell that
    started it, so that would change the product for the tests' sake.
  * The catch: the kernel watches the starting *thread*, not the
    process, so a program ends when the test thread that started it
    ends. Every test holds its server for its own lifetime, and the
    whole `pathlamp` test suite passes with the change.
* **Why the orphans spun.** A normal server does not spin.
  I checked by hand: a `serve --headless` whose parent is gone and
  whose `ctl --stream` client was killed with SIGKILL stayed at 0.2 %
  CPU, and ended on SIGTERM. SIGTERM ends the session through the
  loop's close path, and the mutants broke that path. That explains
  both the spinning and why SIGTERM was ignored. It is not a product
  bug.
* Size: 2 points stands.

## Acceptance criteria

- [x] A test that starts `pathlamp serve` and is killed (SIGKILL)
      leaves no server process behind (tested on Linux).
- [x] Code 6's mutants notes say how many orphans the run left before
      and after.

## Execution notes

* **Crates:** pathlamp (tests/common), maybe pathlamp-platform.
* **Points:** 2.
* **Model:** opus (signals, process lifetime).

## As built

* `pathlamp_platform::spawn::die_with_parent`, as described in
  "Adjusted". `tests/common::isolate` applies it, so every command that
  `common::pathlamp()` and `common::command()` build has it.
* Criterion 1: `crates/pathlamp/tests/server_dies_with_test.rs` runs
  its own test binary again as a helper. The helper starts `serve
  --headless` through `common::pathlamp()`, writes the server's process
  id to a file and sleeps. The test waits until the socket accepts
  connections, kills the helper with SIGKILL, and expects the server
  gone (or a zombie) within 5 s. If the server is still there, the test
  kills it by process id before it fails. Linux only (`/proc`). It was
  red before the change (the server was still running after 5 s).
* `crates/pathlamp-platform/tests/die_with_parent.rs` tests the same
  thing in the platform crate, with `sleep` as the program, so that
  mutants in `die_with_parent` are caught by that crate's own tests.
  Two mutants were tried by hand and caught: the `getppid` comparison
  turned around, and the `prctl` error test turned around.
* Criterion 2: the orchestrator records in code 6's mutants notes how
  many orphans the run left before (25) and after. Left open here.

## Verified (2026-12-17)

25 orphans before, none after the whole mutants run of 2026-12-17 (code 6's notes). Ticked.
