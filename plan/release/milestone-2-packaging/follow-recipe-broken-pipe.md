# The hook recipe's tests do not race the script's early exit

As a maintainer
I want the recipe tests to pass however fast the script exits
so that `cargo xtask stress` does not fail at random.

## Refinement

* **Found 2026-12-05** in commit-show's stress run (3 of 10 runs):
  `without_jq_the_script_exits_0_and_does_nothing`
  (`crates/codeless/tests/follow_recipe.rs`) panics at line 127 with
  `BrokenPipe`: without `jq` the script exits at once, as it should,
  before it reads its input, and the test's `write_all` of the payload
  then meets a closed pipe. The script is right; the test races it.
* `Scratch::run` treats a broken pipe on writing the payload as the
  script not reading it (any other write error still fails), and the
  tests that care whether the script read the payload say so.
* **Split roles:** none. **Points:** 1. **Model:** haiku.

## Acceptance criteria

- [x] `cargo xtask stress` (or the recipe tests 50 times pinned to one
      CPU) passes the recipe tests every run.

## Execution notes

* **Files:** `crates/codeless/tests/follow_recipe.rs`.

## As built

`Scratch::run` takes a broken pipe on writing the payload as the
script not reading it; any other write error still fails the test. The
tests that need the payload read assert on the calls made, so they
still fail if it was not read. The recipe tests passed 50 of 50 runs
pinned to one CPU; no behaviour changed (`xtask red --allow-none`).
