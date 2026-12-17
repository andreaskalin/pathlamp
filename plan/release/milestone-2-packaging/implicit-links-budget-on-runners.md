# The implicit links budget holds on CI runners

As a developer
I want `implicit_links_budget` to fail only when the turn is slow
so that a busy runner is not a red job.

## Refinement

* **Found 2026-12-17** by GitHub run 49988679302 on `main` (24ca6b63),
  job `linux-glibc`: `crates/pathlamp-tui/tests/implicit_links_budget.rs`
  `the_turn_that_shows_the_implicit_links_of_a_large_document_stays_within_the_budget`
  (line 214): 405 ms for the turn that lays the links out (debug,
  bound 400 ms); the turns before it 5 to 16 ms.
* **Not a regression:** measured locally the same day, today's `main`
  and yesterday's (84a7c492) under the same load: slowest turn 61 to
  146 ms against 85 to 196 ms.
* Same shape as search-budget-on-runners and macos-format-budget: measure
  that turn on the runner (print the times in a CI step), then either
  make the turn cheaper (it relays out 50 000 lines) or set the bound
  from the measurement, with the reason in the test's comment. Not a
  bound raised blindly.

## Acceptance criteria

- [ ] The turn's time on the `linux-glibc` and `linux-arm64` runners is
      recorded here; the test passes five CI runs in a row.

## Execution notes

* **Crates:** pathlamp-tui (tests, maybe core). **Points:** 2.
  **Model:** sonnet.
