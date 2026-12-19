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

- [ ] What the two turns spend their time on is recorded here, and
      either the turn is cheaper or the bound says why it is what it is.
- [ ] Both tests pass five CI runs in a row in every job.

## Execution notes

* **Crates:** pathlamp-tui (tests, maybe view and format).
* **Points:** 3. **Model:** sonnet.
