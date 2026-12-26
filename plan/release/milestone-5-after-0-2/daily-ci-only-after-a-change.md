# The daily CI run is skipped when nothing has changed

As the maintainer
I want no full run of code that has had one
so that GitHub's few Macs are not taken for nothing.

## Refinement

* **Andreas, 2026-12-25** (P114). A full run is 9 jobs and about 200 machine minutes, on two
  Macs among others. It starts by itself every day at 04:17 UTC, also when `main` has not
  moved.
* A first job, on schedule only, looks for a full run of the same commit that passed (the
  job `macos-arm64` aside, which often gets no machine). If there is one, the other jobs are
  skipped. A commit whose run failed or was cancelled is run again.
* **Some answers change without a commit:** `cargo deny check` (a new advisory, a crate
  withdrawn). So that check runs every day, by itself, in a minute.
* On a tag, a pull request and by hand nothing is ever skipped: a publish waits for every
  required check of its own run, the Intel Mac among them, and a skipped job must not count
  as passed there.

## Acceptance criteria

- [x] `xtask/tests/workflow.rs`: the gate applies to the schedule only; every check job waits
      for it; `publish` still needs every job it needs today, and cannot run when one of
      them was skipped.
- [ ] A scheduled run on a commit that has passed runs only the gate and `cargo deny check`;
      the first one after a change to `main` is full. Seen once each on GitHub.
- [x] `docs/execution-guide.md` and the workflow's comment say so.

## Execution notes

* **Files:** `.github/workflows/ci.yml`, xtask (test). **Split roles:** none.
* **Points:** 2. **Model:** sonnet.

**As built:** the jobs `gate` and `deny` in `ci.yml`, and `scripts/passed-before.sh`, which judges the jobs of earlier runs of the commit; any doubt means a full run. A run that still waits for an arm64 Mac counts when the required jobs have passed.

**Verified 2026-12-26:** full `ci`: passed at 5278ce08 at the first try, 461 s. To be seen on GitHub: a full scheduled run, and a skipped one the day after without a commit.
