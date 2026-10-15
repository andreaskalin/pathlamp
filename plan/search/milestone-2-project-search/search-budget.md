# Search within budget

As a maintainer
I want project search to stay within a time and memory budget, measured in CI
so that a search on a large repository never makes codeless painful to use.

## Refinement

* A CI benchmark (an `xtask` sub-task, alongside `cargo xtask ci`'s
  other checks) runs `search.tree` against a generated fixture tree of
  10,000 files and records the wall-clock time to the first
  `search.progressed` event.
* The 100 ms figure from the milestone design note is recorded as a
  measured target, not asserted as a hard CI failure threshold — the
  research file carries no verified figure for it.
* The result cap defaults to 5,000 matches, a `config` option; once
  reached, the job's `search.finished` event carries `capped: true`
  and the count of matches found, feeding the notice block in
  `results-document`.
* Memory stays bounded because the walker streams file paths and
  batches of matches through a bounded channel to the job, rather than
  collecting the whole tree's file list or the whole result set in
  memory first; peak memory is proportional to the channel buffer and
  the in-flight batch, not to repository size.
* `job.cancel` on a large `search.tree` run releases the worker within
  one polling interval.

## Adjusted (2026-10-15, against the code)

* **What exists and is reused.** The walk streams already:
  `codeless_fs::walk_while` yields one path at a time and asks
  `keep_going` at every entry, so there is no file list to bound, and
  `codeless_search::tree` (tree-search) reads one file at a time and
  hands matches to a sink in batches. `job.cancel` marks the job
  `cancelled` at once (`jobs/table.rs`) and publishes the finished
  events itself; what this story bounds is how soon the worker
  notices (`Worker::is_cancelled`, read per file and per batch) and
  stops reading. `xtask` has `ci`, `stress`, `fmt`, `clippy`, `test`,
  `deny`, `third-party`, `scripts` (`xtask/src/main.rs`), with options
  such as `--runs`; a `bench` sub-task fits beside `stress`. Options
  are declared in `codeless-config` (search-history says how). The cap
  notice line is results-document's; the result and the event shapes
  are tree-search's (`search.finished` carries the job's `Status`, so
  `capped` and the counts sit in `result`, not beside `state`).
* **What changes.**
  * The option `search.result_cap`, default 5 000, at least 1
    (question 7), read by the handler when a job starts and passed to
    the engine, which stops the walk when the count is reached and
    reports it; `result.capped` is `true` and `result.matches` is the
    cap. results-document's fixed 5 000 becomes the option.
  * The bench: `cargo xtask bench` generates 10 000 small files under a
    temporary directory (a `.git`, ten directories, each file a few
    lines with one match), runs an integration test of codeless-core
    (`tests/search_budget.rs`) with `--nocapture` that starts
    `search.tree` in a session with a loop and prints the time from
    the call to the first `search.progressed` seen by a bus subscriber
    (`search.tree: first batch after N ms on 10000 files`), and prints
    that line in its own output. The 100 ms figure is recorded in the
    story's "As built" after a run on Andreas's machine; the test's
    own assertion is 1 s, so a slow hosted runner does not fail CI
    (question 9). `cargo xtask ci` runs `bench` last, when the
    generation and the run are under a few seconds; else `bench` stays
    on demand and `ci` is unchanged.
  * Memory: Rust gives no portable allocator statistics, so the test
    binary installs a counting `#[global_allocator]` (a `System`
    wrapper keeping the peak of bytes outstanding, no crate) and
    asserts that the peak during a search of the generated tree, with
    the cap raised to cover every match, stays under a fixed ceiling
    (64 MiB above the peak before the search), and that the peak with
    ten times the matches per file grows by less than the matches'
    share. Only this test binary has the allocator.
  * Cancellation: a black-box timing test is a sleep; instead, in a
    session with a loop, `job.cancel` during a search of the generated
    tree, and then no `search.progressed` of that job after the one
    that may already be in flight, and the worker's thread gone, both
    within 200 ms: the engine's `is_cancelled` check is per file and
    per batch, so the bound holds on any machine that reads one small
    file in that time. `cargo xtask stress` covers it, since it runs
    `codeless-core`'s timing-sensitive tests.
* **Files touched:** `crates/codeless-search/src/tree.rs` (the cap),
  `crates/codeless-core/src/commands/search_tree.rs` (the option,
  `capped`), `crates/codeless-config/src/lib.rs` (`search.result_cap`),
  `crates/codeless-core/tests/search_budget.rs` (new; the allocator,
  the timings, the cap), `xtask/src/main.rs` (`bench`),
  `docs/configuration.md`, the generated reference.
* **Split roles:** none (the test touches no sanitising, source
  mapping or main-loop code; the jobs table is not the loop).
* **Points:** 5, unchanged.
* **Model:** opus (the allocator, the timings, the xtask).

## Acceptance criteria

- [ ] `cargo xtask bench` generates a 10 000-file tree, runs
      `search.tree` on it and prints the time from the call to the
      first `search.progressed` event as one line of its output; the
      test behind it fails above 1 s.
- [ ] `search.tree` on a tree with more than 5 000 matches stops at
      the cap: `result.capped` is `true`, `result.matches` is 5 000,
      `search.finished` carries that result, and the results document
      ends with the notice line; with `search.result_cap` set to 10,
      it stops at 10. The option refuses 0.
- [ ] With a counting global allocator in the test binary, the peak
      memory during a search of the generated tree, cap raised to
      cover every match, stays under a fixed ceiling, and ten times the
      matches per file does not raise the peak in proportion.
- [ ] `job.cancel` during a search of the generated tree: within
      200 ms no further `search.progressed` of that job is published
      and the worker thread has ended; `job.status` is `cancelled` at
      once.

## Execution notes

* **Crates:** codeless-search (the cap), codeless-config (the option),
  codeless-core (the handler, the tests), xtask (`bench`)
* **Commands:** `search.tree` (cap and `capped` behaviour; no new
  command)
* **Depends on:** tree-search, scopes, results-document
* **Model:** opus
