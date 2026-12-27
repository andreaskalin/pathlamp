# The whole suite fits on the disk of a hosted runner

As a developer
I want the daily CI run to have room for all test programs
so that a red job means a fault and not a full disk.

## Refinement

* **Found 2026-12-27** in GitHub run 52099653144 on `main` (e046765b): `linux-glibc` and `linux-musl` failed while linking with "No space
  left on device"; `linux-no-tree-sitter` died of the same (its log is lost, the annotation of the job says so: the runner could not
  write its own). `macos-arm64` in that run got no runner at all, which is GitHub's capacity and no fault here.
* The workflow asks for `CARGO_PROFILE_DEV_DEBUG: "line-tables-only"`. Each test file is a program of its own, and there are ever more.
* **Settled 2026-12-27:** no debug information in the workflow (`CARGO_PROFILE_DEV_DEBUG: "0"`), and the test programs are stripped of
  symbols (`CARGO_PROFILE_TEST_STRIP: "symbols"`), as local runs do. No test is left out. The cost is a backtrace without line
  numbers; the place of a panic is still told. The same change is tried first for 0.2.1: take over what is found enough there.

## Acceptance criteria

- [ ] The three Linux jobs of a full run on `main` pass without filling the disk.
- [ ] The free disk after the tests is written in the log of each Linux job, so that the next shortage is seen before it comes.

## Execution notes

* **Files:** `.github/workflows/ci.yml`; its test is `cargo test -p xtask --test workflow`. No red commit (`--allow-none`).
* Waits for pushing to be allowed. **Points:** 1. **Model:** sonnet.
