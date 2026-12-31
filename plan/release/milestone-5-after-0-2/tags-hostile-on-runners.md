# The hostile tags test holds on a slow CI runner

As a developer
I want the test of a thousand almost matching tags patterns to pass on the
hosted runners
so that a slow machine is not a red job.

## Refinement

* **Found 2026-12-21** in GitHub run 50794239471 on `main`, job
  `linux-no-tree-sitter`, debug:
  `crates/pathlamp-index/tests/tags_hostile.rs`
  `a_thousand_long_almost_matching_patterns_do_not_stall_a_lookup` did not
  finish within its 20 s timeout. It searched a 2 MiB file for 1000 patterns
  of 10 000 bytes each. It passed in the other jobs, and on 2026-12-22.
* tags-pattern-bounded made each pattern's match bounded in time; the test
  guards against a stall, not a speed. Measure how long the lookup takes
  locally, in debug and release, and how close the runners come to 20 s.
* Same shape as long-line-budgets-on-runners: find what the lookup spends
  its time on, then make it cheaper or set the bound from the measurements,
  with the reason in the test's comment. Not a bound raised blindly.

## Acceptance criteria

- [x] What the lookup spends its time on is recorded here, and either the
      lookup is cheaper or the bound says why it is what it is.
- [x] The test passes five CI runs in a row in every job.

## Execution notes

* **Crates:** pathlamp-index (tests, maybe the tags lookup).
* **Points:** 2. **Model:** sonnet.

## As built (2026-12-22)

Measured here (fast desktop, one test thread, three runs each): debug
5.7-5.9 s, release 0.06-0.07 s. A runner 3-6 times slower than this
machine in debug (see long-line-budgets-on-runners) comes to 17-35 s, so
the one failure against the 20 s timeout is explained.

Where the time went: not in matching. Each of the 1000 patterns is longer
than `LONGEST_PATTERN` (512), so `Pattern::matches` answers "not given" at
once. But `hints` called it from inside `text.split(|b| b == b'\n')`, and
the first line of the source is 2 MiB: finding its end was done again for
every one of the 1000 entries, 2 GB of closure calls (about 4.6 s of the
5.8 s in debug). The same repeat happened for short patterns after the
8 MiB scan budget was used up (budget 0), as each later entry again
walked the first line before being refused.

Done: a cheaper lookup, same results.
* `hints` skips an entry whose pattern is oversized, or when the budget is
  0, before it reads the source or splits a line.
* `Pattern` records `oversized`; a raw pattern over `2 * LONGEST_PATTERN +
  2` bytes (unescaping at most halves it) is not decoded at all.
* `parse_address` finds the closing delimiter over bytes, not chars (the
  delimiter and backslash are ASCII, and no byte of a multi-byte char is).
* Result: debug 56-84 ms (about 70 times less), release 30-80 ms. The test
  keeps its 20 s bound, which is now far from the cost and still catches
  a stall.

No new failing test: the cost here was 4-5 s, which no bound that is safe
on a runner would turn red, so there is no `red:` commit (a change that
makes it faster, not different; `xtask red --allow-none`). The existing
tests, including the property tests of the bounded match, pass.

The criterion "five CI runs in a row" waits for CI.

**Ticked 2026-12-31:** the test passed in every job that ran it, in all runs on GitHub from run 51637303209 (12-24) to 52744429193 (12-30), arm64 Macs among them.
