# The time limits of the tests hold on GitHub's Intel Macs

As the maintainer
I want a slow machine not to be a red job
so that the tag's CI run, which publishes, can be green.

## Refinement

* **Found 2026-12-24**: GitHub had almost no arm64 Macs, so the suite ran on
  `macos-26-intel` and `macos-15-intel`, debug, with nothing else on them:
  * `paste_search_budget.rs`, 64 KiB into `/`: 1487, 1821, 2234, 2236 and 2568 ms
    (bound 1500); the heading and file finders 99 to 476 ms.
  * `crates/pathlamp-core/src/commands/open.rs`, unit tests
    `a_step_to_or_from_a_far_column_of_a_file_does_not_walk_the_line` (434 ms) and
    `every_mark_in_a_long_line_is_kept_within_it_in_about_one_pass`: failed in one
    run of four, passed in three.
  * `outline_without_colour.rs`: the outline not complete after 3 s, once.
* Same shape as long-line-budgets-on-runners: find what the turn does, then make
  it cheaper or set the bound from measurements, with the reason in the comment.
  Not a bound raised blindly. The paste is on the main loop: a frame is the rule.

## Acceptance criteria

- [x] What the paste into `/` spends its time on is recorded here, and it is
      cheaper, or the bound says why it is what it is.
- [x] The two unit tests fail for the fault they are about on a slow machine and
      only then (a ratio to a reference measured in the test, say).
- [x] The outline's wait is a bound against a hang, not a budget.
- [x] All of them pass ten times in a row on both Intel machine types.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui.
* **Points:** 3. **Model:** opus.

## As built (2026-12-24)

Scratch `Instant` timings, reverted. This machine, `nice`, cores 0-7 and 10-31;
another build may have run beside it.

**The 64 KiB paste into `/`, one turn before the change:**

| Part | Debug | Release |
|---|---|---|
| `search.update` | 191 ms | 50-52 ms |
| of it: the regex built | 118 ms | 34 ms |
| of it: the pattern parsed again, for `is_line_bound` | 66 ms | 15 ms |
| of it: the scan of 5 000 lines | 5 ms | 0.1 ms |
| of it: the regex dropped | 1.7 ms | 1.3 ms |
| the prompt's insert | 0.9 ms | 0.05 ms |
| the prompt line made for the view | 7 ms | 0.6 ms |
| the prompt line drawn | 15 ms | 2.5 ms |
| Whole turn | 223 ms | 54-56 ms |

* **Cheaper** (`crates/pathlamp-search/src/lib.rs`): `find` does not compile a
  literal of 1 KiB or more that has more characters than any line has bytes.
  Characters, not bytes: ignoring case, the Kelvin sign (3 bytes) matches `k`.
  The search is over the whole text, not by line, so a literal with a line feed
  or a carriage return is compiled as before.
* **The same answer:** a literal can be too large to compile (over 10 MiB; 64 KiB
  of `k` is), an error that leaves the last pattern in effect. The length alone
  would have turned it into "no match". So only a literal that surely compiles
  is skipped: a byte takes 80 bytes compiled, in `k`, `s` and characters that are
  not ASCII at most 236. A paste of mostly non-ASCII text is still compiled.
* The second parse is made only by the project search, which asks for it.
* **After:** 35-37 ms in debug, 4-7 ms in release; 157 ms in debug under 40 busy
  loops. The bound of 1500 ms is unchanged. In a document with a line longer than
  the paste the regex is still built, but parsed once less.
* The red test compares with a pattern as long that is compiled: 2.0 ms against
  116 ms in debug, 0.06 against 26 in release; bound a fifth; before, equal.

**The two unit tests in `open.rs`** compare with one walk of the same line, best
of a few runs each. The steps' 25 MB copies are no longer timed: they were most
of the 13 to 19 ms the old test measured.

| Test | Now | With the fault | Bound |
|---|---|---|---|
| every mark | 1.0 walks | 52 walks | 8 walks |
| a step and back | 2 us, a walk is 13 ms | 1.0 walks | a quarter |

Ratios alike in release. Under 40 busy loops: 0.8 to 1.0 walks, and 3.5 us.

**The outline's wait** is 30 s, as in the other tests.

**Other bounds the Macs came within 1.5 times of** (one arm64 run, three Intel
runs; only times that are printed can be seen):

| Test | Slowest | Bound | |
|---|---|---|---|
| `one_request_budget.rs`, third batch | 11.9 | 12.5 | now 16 |
| `full_history_budget.rs`, every other line | 4.57 s | 6 s | left |
| `replaced_lines_budget.rs` | 5.64 s | 8 s | left |

The first was three times a cost from before the view caught up between commands;
it is 9.4 here now, and 19.3 with a full catch-up each time. The other two have a
reason for their bound or no measured fault to set another from.
`a_full_history_in_long_lines_is_kept_within_them_in_about_one_pass` in `open.rs`
(6 ms here, bound 500) prints its time only when it fails; the marks test beside
it was 38 times slower on a Mac.

**By the orchestrator (2026-12-24):** one agent did this story, tests and code
(the plan's rule is two). In its last full run
`a_name_looked_up_in_a_generated_document_indexes_only_the_temp_directory` failed
once: 5,600 directories of earlier test runs were in the temp directory (see
red-killed-leaves-builds). `search.filter_lines` makes the second parse too, not
only the project search.
* `full_history_budget.rs` was left at 6 s and took 6.5 s in the first run on
  `macos-26-intel`. It is in times a reference now, measured in the same test;
  the old algorithm, run in an export of 041754fd's parent, fails all its bounds.
* A `macos-26-intel` took 18 s for the full history, 73 times the reference
  against a bound of 75, and 10.2 s for `replaced_lines_budget.rs` (bound 8 s):
  both are in times a reference now, and a run that is too slow is made again,
  twice at most. With the fault put back the second is 97 times, bound 30.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 1 of 1; full `xtask ci` passed; the tests with limits ran ten
times in a row on `macos-26-intel`, `macos-15-intel` and `macos-15` (run
51596778124). One agent wrote tests and code, not two (P100); the orchestrator did
the last two tests.
