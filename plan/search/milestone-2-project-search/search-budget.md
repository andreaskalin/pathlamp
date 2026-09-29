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

## Acceptance criteria

- [ ] A CI benchmark task runs `search.tree` on a generated 10,000-file
      fixture tree and records the time to the first
      `search.progressed` event as build output.
- [ ] `search.tree` on a fixture producing more than 5,000 matches
      stops at the cap; `search.finished` reports `capped: true` and
      the match count found before stopping.
- [ ] A fixed test asserts memory used while searching a generated
      tree of 10,000 small files with many matches each stays under a
      fixed ceiling, not proportional to the total match count.
- [ ] `job.cancel` during a large `search.tree` run completes within
      200 ms of the call, verified by a black-box timing test.

## Execution notes

* **Crates:** codeless-search, codeless-command (jobs), xtask
  (benchmark task)
* **Commands:** `search.tree` (cap and `capped` behaviour; no new
  command)
* **Depends on:** tree-search, scopes, results-document
* **Model:** opus
