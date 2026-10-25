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

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.**
  * The start order is already "first frame first": `viewer::run`
    reads the capabilities, opens the document (`EventLoop::open`:
    `doc.open`, the view follows it, `tokens::refresh` starts the
    highlighting job, `implicit::refresh` the implicit-link job,
    `toc::refresh` the outline), enters the terminal and draws the
    first frame (`Runtime::run` → `draw`) before the first event. The
    highlighting job delivers the lines near the screen first
    (`docs/configuration.md`), the index is a job, the layout is a
    window with a height pass measured on demand (viewport-layout,
    P59, `crates/codeless-tui/src/window.rs`). The query batch goes
    out after the first frame. So "lazy after the first frame" is the
    design as built; this story measures it and guards it.
  * The harness (`crates/codeless-ptytest`): `Harness::spawn` clears
    the environment and sets `TERM`, `COLORTERM`, `LANG=C.UTF-8`,
    `TZ=UTC`, `SHELL=/bin/sh`, a temporary `HOME` (which isolates the
    configuration and state directories) and `--no-query`
    (`Options::default()`), and starts the child in a PTY of the given
    `Size`; `wait_for` wakes on every read from the PTY (a condition
    variable, no polling), so the time to the first frame is measured
    to the read's granularity. The five fixed conditions of the last
    criterion are the harness's own, for every test.
  * `xtask`: `ci`, `stress` (pins to one CPU), `gen-large` (a mixed
    text file of N bytes, `xtask/src/fixtures.rs::large_text`), and
    `bench`, which search 2's search-budget is adding now (a generated
    tree, one integration test with `--nocapture`, the time printed;
    P60, question 9: the test asserts 1 s, the 100 ms target is
    recorded). This story adds the second bench beside it.
  * `codeless render --color=always` waits for the whole highlighting
    job before it prints (`render.rs::render_file_styled`), which gives
    a black-box proof that the viewer's first frame does not.
  * Today's floor, Andreas's machine, process start included:
    `codeless render` of a 70 KiB, 1 749-line Rust file takes about
    17 ms in release and 75 ms in debug; `docs/command-signatures.md`
    (28 KiB) 22 ms and 101 ms. The 50 ms target is plausible in
    release and not in debug.
* **What the story got wrong or left open.**
  * "Depends on: pager-mode": no; the viewer's start path exists. It
    depends on search-budget's `cargo xtask bench` (same sub-task,
    same file).
  * "Fails the build if time to first frame exceeds a documented
    threshold": CI runs debug builds under `cargo xtask ci`, where
    50 ms is out of reach and a loaded hosted runner is slow. Two
    thresholds (milestone question 9): the test asserts 2 s in
    `cargo xtask ci` (debug, never flaky); `cargo xtask bench` builds
    release and runs the same test with 200 ms
    (`CODELESS_BENCH_FIRST_FRAME_MS`); 50 ms is the target, measured
    on Andreas's machine and recorded in this story's "As built", as
    search-budget does.
  * "Ordinary size" (question 10): 100 KiB, about 2 000 lines, for
    both fixtures, generated deterministically by the test at run time
    into a temporary directory, not committed: markdown with headings
    of three depths, paragraphs, lists and fenced Rust blocks; Rust
    with functions, comments and strings (so highlighting has work).
    `fixtures.rs` gets the generators beside `large_text` and
    `gen-large` a `--kind` for them, so a human can make the same
    files.
  * "A test double that sleeps" (question 11): there is no injection
    point for the highlighter in the binary and none is added. The
    proof is by size: a 2 MB Rust fixture's first frame stays within
    the same threshold and within three times the 100 KiB fixture's,
    while `codeless render --color=always` of it, which waits for the
    whole job, takes longer (both printed). A first frame that waited
    for highlighting would grow with the file.
  * "Verified by inspecting the job's harness configuration" is not a
    test. The bench prints its conditions on its own line (`TERM`,
    `COLORTERM`, `LANG`, `TZ`, the size, `--no-query`, the build and
    the threshold) beside the figures.
  * Missing: the pipe, the pager's main case. `cat fixture.md |
    codeless` (through `sh -c`) is measured too; its first frame
    includes the stream's first read (at most 100 ms, `stream.rs`).
  * "First frame" is: the first document row of the fixture is on the
    screen and the status line shows the position (`wait_for`); the
    clock starts before `Harness::spawn`. The median of five runs is
    the figure, so one slow process start does not fail CI.
* **Files touched:** `crates/codeless/tests/startup_budget.rs` (new),
  `xtask/src/fixtures.rs` (the two generators, `--kind`),
  `xtask/src/main.rs` (`bench`'s second step, `gen-large --kind`),
  `docs/execution-guide.md` or the `xtask` usage text (how to run the
  bench), this story's "As built" (the figures).
* **Split roles:** none (a test and a task; no code of the loop,
  sanitising or source mapping changes).
* **Points 3 → 4**: two generators, three measurements, the size
  proof and the release run.
* **Model:** opus (timings, the xtask; search-budget's precedent).

## As built (2026-10-19)

* **The test** is `crates/codeless/tests/startup_budget.rs`, five
  tests run one at a time; `cargo xtask ci` runs it in its `test` step
  (debug, 2 s), and `cargo xtask bench` runs it as its second step on a
  release build with `CODELESS_BENCH_FIRST_FRAME_MS=200`, after the
  search budget's step, which is unchanged. `bench` is now a list of
  steps (`BENCH_STEPS` in `xtask/src/main.rs`), each with its package,
  test, the prefix of the lines it shows (`codeless: ` here), whether
  it builds release, and its environment.
* **The generators** are in `xtask/src/fixtures/ordinary.rs`, a file
  of plain `std` that the test includes by `#[path]`, so that the test
  and `cargo xtask gen-large --kind markdown|rust` make the same files
  without a shared crate. This file was not in the adjusted file list;
  `fixtures.rs` itself could not be included, as its tests would run
  in the codeless test binary. Each file is a structure of fixed and
  flexible lines; the flexible ones share out the bytes that are left,
  so the size and the line count (`bytes × 2000 / 102400`) are exact.
  At least 1 KiB; `gen-large` refuses less. `write_large_file` became
  `write_generated` with a `Kind`.
* **The render limit.** `codeless render --color=always` of the
  2 MiB file takes about 28 s in debug: the test stops it after 10 s
  and prints `render --color=always stopped, not done after N ms`,
  which is still longer than the first frame. Release finishes it.
* **Measured on this machine**, while a mutation-testing run used two
  cores, medians of five:

  | Fixture | Debug (`ci`) | Release (`bench`) |
  |---|---|---|
  | markdown, 100 KiB, 2 000 lines | 109–117 ms | 24–32 ms |
  | Rust, 100 KiB, 2 000 lines | 42–82 ms | 13–18 ms |
  | markdown on a pipe, 100 KiB | 101–375 ms | 20–24 ms |
  | Rust, 2 MiB, 40 960 lines | 98–102 ms | 52–65 ms |
  | `render --color=always`, 2 MiB | 27.6 s (stopped at 10 s) | 3.3–6.0 s |

  The 50 ms target is met in release for every 100 KiB case. Nothing
  was optimised.
* **Finding: the 2 MiB criterion is on the edge in release.** The
  2 MiB Rust first frame is 3 to 4 times the 100 KiB one in release
  (52–65 ms against 13–20 ms), around the "three times" of the
  criterion, so `cargo xtask bench` failed on it in three of four
  runs. In debug, where the process start
  weighs more, it passed every run (2.4 times at worst, 102 ms against
  42 ms), but with little margin: a fast 100 KiB run below 34 ms would
  fail it, so the test can flake in `cargo xtask ci`. The growth is not the highlighting: a plain
  text file of 2 MiB, which has none, takes 68 ms, and the Rust first
  frame grows about linearly, 30 ms at 1 MiB and 88 ms at 4 MiB, while
  the render that waits for the highlighting takes seconds. It is the
  open itself, about 20 ms a MiB (`codeless render` without colour of
  the 2 MiB file, open and the whole layout, takes 0.37 s and 300 MB).
  A markdown file of 2 MiB takes 242 ms to its first frame, above the
  200 ms bound, which no criterion covers. Both are for Andreas: keep
  the factor and optimise the open in another story, or prove the size
  point by a factor against a plain text file of the same size, or
  against the render.
* **Decision P66 (Andreas, 2026-10-25):** the factor of three is
  printed, not asserted, and the goal moves to the backlog entry
  "Opening a large file is slow"; this story merges without it. The
  2 MiB first frame stays asserted within the threshold.

## Acceptance criteria

Revised on 2026-10-19: two thresholds, generated fixtures, the proof
by size, the pipe, the conditions printed. Revised on 2026-10-25: the
factor is printed, not asserted (P66).

- [x] `cargo xtask ci` runs `crates/codeless/tests/startup_budget.rs`:
      it generates the 100 KiB markdown and Rust fixtures, starts the
      viewer on each in the harness (80×24, `Options::default()`),
      measures from before `Harness::spawn` to the first frame, median
      of five, prints one line per fixture (`codeless: first frame
      after N ms, markdown, 102400 bytes, 2000 lines, debug`), and
      fails above 2 s, or above `CODELESS_BENCH_FIRST_FRAME_MS` when
      set.
- [x] `cargo xtask bench` builds release and runs the same test with
      the threshold 200 ms, printing its lines in the task's own
      output; search-budget's step stays. The 50 ms target and the
      measured figures are recorded in this story.
- [x] The markdown fixture on a pipe (`cat fixture.md | codeless`)
      is measured and asserted the same way, on its own line.
- [x] A 2 MB Rust fixture's first frame is within the threshold, and
      `codeless render --color=always` of it takes longer than that
      first frame. The factor of its first frame to the 100 KiB
      fixture's is printed, not asserted: the factor-of-three goal is
      in the backlog entry "Opening a large file is slow" (P66). The
      figures are printed.
- [x] The conditions are printed on one line: `TERM`, `COLORTERM`,
      `LANG`, `TZ`, the size, `--no-query`, debug or release, the
      threshold; the harness gives an isolated `HOME`.
- [x] If the 50 ms target is missed in release on Andreas's machine,
      the figure is reported in "As built" and nothing is optimised
      here (the refinement's last point stands).

## Execution notes

* **Crates:** codeless (the test), xtask (`bench`, the generators).
* **Commands:** none.
* **Depends on:** search 2's search-budget (`cargo xtask bench`),
  merged first; not on pager-mode.
* **Model:** opus.
* **Points:** 4.
