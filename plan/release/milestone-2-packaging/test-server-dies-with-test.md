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

## Acceptance criteria

- [ ] A test that starts `pathlamp serve` and is killed (SIGKILL)
      leaves no server process behind (tested on Linux).
- [ ] Code 6's mutants notes say how many orphans the run left before
      and after.

## Execution notes

* **Crates:** pathlamp (tests/common), maybe pathlamp-platform.
* **Points:** 2.
* **Model:** opus (signals, process lifetime).
