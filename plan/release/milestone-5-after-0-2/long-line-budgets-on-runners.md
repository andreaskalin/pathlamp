# The long line budgets hold on a slow CI runner

As a developer
I want the budgets of a 16 MiB line and of formatting a line at the cap
to hold on the hosted runners
so that a slow machine is not a red job.

## Refinement

* **Found 2026-12-19** in GitHub run 50473976074 on `main` (c2c480c2),
  job `linux-musl`, debug: `crates/pathlamp-tui/tests/long_line_budget.rs`
  `a_line_of_16_mib_with_text_that_is_not_ascii_scrolls_sideways_within_the_budget`
  took 2295 ms (bound 2000), and `format_budget.rs`
  `formatting_a_one_line_file_at_the_cap_stays_within_the_budget`
  427 ms (bound 400).
* The runner was slow, about 1.4 to 1.9 times the day before on the same
  commit: 1470 and 314 ms in run 50277223886 (`linux-musl`), and the
  other lines of `long_line_budget` scaled alike. `linux-glibc` took
  1819 ms in the failing run, so the margin is thin there too.
* Same shape as implicit-links-budget-on-runners: find what the turn
  does, then make it cheaper or set the bound from the measurements,
  with the reason in the test's comment. Not a bound raised blindly.

## Acceptance criteria

- [x] What the two turns spend their time on is recorded here, and
      either the turn is cheaper or the bound says why it is what it is.
- [x] Both tests pass five CI runs in a row in every job.

## Execution notes

* **Crates:** pathlamp-tui (tests, maybe view and format).
* **Points:** 3. **Model:** sonnet.

## As built (2026-12-19)

Measured with scratch `Instant` timings in `ViewState::scroll_sideways`,
`set_document_format`, `DocView::lay_out_keeping` and `hold`, reverted
afterwards (no code change). Six runs of each test binary, one test
thread, `nice -n 19 ionice -c3 taskset -c 0-7,10-31`, debug and release.

`view.hscroll {"offset":10}` on the 16 MiB non-ASCII line (8192 pieces),
from the wrapped view:

| Part | Debug | Release |
|---|---|---|
| `max_hscroll`: measure all 8192 pieces chopped, for the widest line | 141-191 ms | 66-70 ms |
| `relayout`: lay out the chopped window, 33 pieces (REACH, 64 KiB) | 230-292 ms | 35-36 ms |
| measuring those 33 pieces (inside the relayout) | 0.6 ms | 0.3 ms |
| `show_place` (window held, laid out again) | 4.5-5.1 ms | 1.8 ms |
| `active_rows`, `cursor_place` | under 10 us | under 1 us |
| Whole turn | 490-552 ms | 113-118 ms |

`view.format` of a one-line JSON file at the cap (64 KiB):

| Part | Debug | Release |
|---|---|---|
| `Formats::make` (plan) | 1.6-1.7 ms | 0.2-0.3 ms |
| `relayout`: the line laid out as one block of one piece | 61-66 ms | 17 ms |
| rest (`doc_rows`, `cursor_place`, `take_format`) | under 0.1 ms | under 0.1 ms |
| Whole turn | 72-77 ms | 19-20 ms |

Nothing is done twice: the 150 ms in debug that `max_hscroll` spends is
the widest line of the whole document, kept in `reach` for later scrolls,
and the relayout measures its 33 pieces again for 0.6 ms only. The rest is
layout of text, in proportion to the bytes laid out (the window of a
chopped line holds `REACH` = 64 KiB, which is the design of
long-line-layout-cost; the one-line formatted file is one block laid out
whole, which is what `format.max_line` caps). A debug build is 4 to 7
times slower than release on those loops. The runners were 3 to 6 times
slower than this machine in debug (hscroll 1407-2295 ms against 490-552;
format 218-427 ms against 72-77), so no fix removes the margin problem.

Decision: bound set from the measurements, no code change.
* `long_line_budget.rs` debug bound 2000 -> 4000 ms (1.7 times the slowest
  runner, 2295 ms). It still fails on what the file guards: the first
  sideways scroll took 5.4 s here before sideways-reach-cost, and the open
  and wrap turns 8 to 9.5 s before the pieces, all slower on a runner.
  Release stays 400 ms (113-118 ms here).
* `format_budget.rs` debug bound 400 -> 800 ms (1.9 times the slowest
  runner, 427 ms). The one-line turn is the one that sets it; the other
  tests of the file start a job or scroll, 1-16 ms, and a 24 MiB file
  formatted on the main thread would take seconds. Release stays 100 ms
  (19-20 ms here).

Left, not done (behaviour, so not for this story): a smaller chopped window
(REACH) or a lazier layout of its pieces would cut the 230-290 ms
relayout, and a widest-line index kept from the open would remove the 150
ms in `max_hscroll`; each is a change to the window design, about 5
points, and not needed at the new bounds. The criterion "five CI runs in
a row" waits for CI.

* Orchestrator, 2026-12-19: `ci --affected` passed (no behaviour:
  `xtask red --allow-none`). Merged; ticked after five CI runs in a row.
* Five runs in a row: 3 of 5, runs 50602164190, 50611606159 and
  50621026059 (2026-12-20; both tests passed in every Unix job).
* **Failed again 2026-12-24** (run 51648576904, `macos-26-intel`, the only failure): the
  first sideways scroll of the line that is not ASCII took 4327 ms in debug, bound 4000;
  the ASCII one 3407 ms. The five in a row start over. No larger number: the bound becomes
  times a reference measured in the same test, and a run that is too slow is made again,
  twice at most, as budgets-on-slow-macs did for its two; with the old fault put back it
  must still fail. It holds up the publish rehearsal: a publish waits for this job.

## As built (2026-12-25)

Test files only. The bounds of `long_line_budget.rs` and `format_budget.rs` are in
times a reference measured beside the turns
(`crates/pathlamp-tui/tests/turn_budget/mod.rs`): `pathlamp_layout::layout` of 64 KiB
of short lines that are not all ASCII, the fastest of five; 31 ms here in debug,
5 ms in release. 16 KiB was tried first: 8 and 1.3 ms, too short.

* **Why this one:** laying out text is most of the slowest turns in debug, and it goes
  through no viewer and no pieces, so the faults below do not make it slower.
* **A run that is too slow is made again**, twice at most: a new viewer, a new
  reference and every turn of the test, since the widest line is kept after the first
  sideways scroll. The assertions that are not about time are checked in each run.

This machine, `nice`, cores 0-7 and 10-31; other programs ran beside it. In times the
reference, the slowest seen: "now" in 16 runs of each file, "loaded" under 40 busy
loops in 3 runs in debug and 5 in release.

| Turn | Debug now | loaded | Release now | loaded |
|---|---|---|---|---|
| first sideways scroll, not ASCII | 16.7 | 18.6 | 25.1 | 40.1 |
| reload at the end, not ASCII | 22.6 | 11.2 | 25.2 | 13.2 |
| open | 7.1 | 9.4 | 19.1 | 31.2 |
| wrap off | 11.7 | 17.2 | 10.3 | 22.4 |
| wrap on | 1.9 | 1.9 | 1.6 | 1.5 |
| to the end or the bottom | 10.7 | 18.1 | 18.3 | 26.1 |
| **Bound, `long_line_budget.rs`** | **40** | | **50** | |
| `view.format`, one line at the cap | 2.6 | 2.6 | 4.1 | 9.9 |
| slowest turn while the job ran | 1.5 | 1.5 | 4.9 | 8.4 |
| **Bound, `format_budget.rs`** | **7** | | **9** | |

No test failed. The loaded release runs of `format_budget.rs` had a bound of 8 and
made two runs again; it is 9 since.

With the old faults put back, in copies of the tree, the least of the runs:

| Fault | Debug | Release |
|---|---|---|
| the line not cut in pieces: open | 169 | 163 |
| the same: wrap off, wrap on | 129, 131 | 131, 157 |
| every piece laid out to find the widest: sideways scroll | 238 | 237 |
| the tree before sideways-reach-cost (e2f67d3a): sideways scroll | 172 | 95 |
| the tree before long-line-layout-cost: open | not run | 138 |
| the same: wrap off, wrap on | not run | 99, 98 |
| the plan of the 24 MiB file made in the turn: `view.format` | 19.4 | 17.1 |

Each test of a turn with the fault failed after three runs. The last fault was timed
once in each build: the test then stops at "the reason is pending", before the bound.
It takes 598 ms in debug and 84 ms in release, not the seconds written above, so
the old bounds (800 and 100 ms) did not catch it by time.

**Room on a slow runner**, an estimate, since the reference has not been timed there:

* In the runs of 2026-12-19 the sideways scroll took 5.4 and 4.7 times the one-line
  `view.format` (2295 over 427 ms, 1470 over 314), here 6.7 times. That format is 2.4
  times the reference here, so the scroll was about 11 to 13 there: 3 times under 40.
* On the `macos-26-intel` of 2026-12-24 (4327 ms) only the scrolls are known. If it
  scales as here, 16 times, the bound is about 10.8 s there: 2.5 times room.
* **The thinnest is `format_budget.rs` in release:** 1.8 times room and 1.9 times to
  the fault. CI runs debug, with 2.7 times on each side.

**Intel Macs, 2026-12-25** (run 51742016928, debug, ten rounds each on `macos-26-intel` and
`macos-15-intel`): every test passed every time, and no run was made again. The reference
took 99 to 239 ms there, 31 ms here.

| | Slowest ratio | Median | Bound |
|---|---|---|---|
| First sideways scroll | 31.1 | 16 and 21 | 40 |
| Reload at the end of the line | 25.0 | | 40 |
| Slowest turn while the formatting job ran | 6.8 | 1.2 and 2.0 | 7, now 10 |
| `view.format` | 5.3 | 1.5 and 2.0 | 7, now 10 |

The debug bound of `format_budget.rs` went from 7 to 10 for the third row; the fault is 19.

**Ticked 2026-12-31:** both tests passed in every job that ran them, in all runs on GitHub from 12-25 to 12-30 (run 51777784112 to 52744429193), arm64 Macs among them.
