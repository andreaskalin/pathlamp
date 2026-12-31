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
* **Measured 2026-12-27** on a private runner with the branch of 0.2.1 (1,039 test programs): those two settings alone ran full. With the
  runner's preinstalled tools deleted first (Android, .NET, Swift, ghcup, the tool cache, mounted into the container by `volumes`) `linux-glibc` passed: 42 GB free after the first step,
  19 at the end, a target folder of 22 GB, in 67 minutes on 2 cores. `main` has some 230 programs more, about 5 GB by proportion. Both are taken over.
  `cargo xtask ci-container` runs the same steps on a developer's machine and mounts none of it (a test holds that).
* **The second way, when that is full again:** build and run the suite in parts, and delete each part's programs before the next.
* **2026-12-28:** the job on the Intel Mac has three hours, not two: the release job for 0.2.1 ran into the limit there. To be seen in the same run on GitHub.

## Acceptance criteria

- [x] The three Linux jobs of a full run on `main` pass without filling the disk.
- [x] The free disk after the tests is written in the log of each Linux job, so that the next shortage is seen before it comes.

## Execution notes

* **Files:** `.github/workflows/ci.yml`; its test is `cargo test -p xtask --test workflow`. No red commit (`--allow-none`).
* Waits for pushing to be allowed. **Points:** 1. **Model:** sonnet.

**As built 2026-12-27:** merged on `main`, not pushed. To be ticked when the three jobs have passed there.

**Ticked 2026-12-31:** the three Linux jobs passed in run 52557251391 (12-29, 5e62344a) with 44 to 60 GB free after the tests; no run since 12-27 has run out of disk.
