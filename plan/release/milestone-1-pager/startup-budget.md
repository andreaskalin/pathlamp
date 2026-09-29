# Start-up within budget

As a maintainer
I want a CI benchmark that measures time to first frame
so that a future change cannot silently make codeless too slow to use
as a pager without anyone noticing until a user complains.

## Refinement

* Target: first frame within 50 ms for a file of ordinary size. The
  milestone's design notes state this as a target to measure, not a
  contractual gate — a tracked benchmark with a documented threshold.
  No research file gives a concrete "ordinary size," so this story
  defines one explicitly, documented in the benchmark itself, rather
  than leaving it implicit.
* Highlighting and indexing are lazy: the benchmark separates "time to
  first rendered frame" from "time to fully highlighted, fully indexed
  content," since the budget applies to the former. A file that
  highlights slowly but still shows readable text within budget
  passes; one that blocks the first frame on highlighting does not.
* Runs as a `cargo xtask ci` benchmark job, using the PTY harness
  (`codeless-ptytest`) at a fixed terminal size, matching the
  project's determinism rules for terminal tests (fixed size, explicit
  environment, no wall-clock content).
* Measures both a markdown fixture and a source-code fixture of the
  same defined "ordinary size," since the two take different paths
  and a regression in either should be caught.
* Out of scope: optimising anything the benchmark finds slow — if this
  story's benchmark reveals the budget is already missed, that is a
  finding to report up, not a licence to redesign the rendering path
  inside this story.

## Acceptance criteria

- [ ] A CI job measures wall-clock time from process start to first
      rendered frame for a defined "ordinary size" markdown fixture
      and reports the number.
- [ ] The same job measures the equivalent for a source-code fixture
      of the same defined size.
- [ ] The benchmark fails the build if time to first frame exceeds a
      documented threshold, with the threshold and the fixture sizes
      stated in the benchmark's own output.
- [ ] A fixture with syntax highlighting artificially slowed (a test
      double that sleeps) still passes the first-frame benchmark,
      proving highlighting does not block the first frame.
- [ ] The benchmark runs under the same fixed-size, fixed-environment
      conditions as other PTY tests (`TERM`, `COLORTERM`,
      `LANG=C.UTF-8`, `TZ=UTC`, isolated `HOME`), verified by
      inspecting the job's harness configuration.

## Execution notes

* **Crates:** codeless, xtask.
* **Commands:** none.
* **Depends on:** pager-mode.
* **Model:** sonnet.
