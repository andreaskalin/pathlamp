# Opening a large markdown file never stalls the viewer for its links

As a reader opening a long markdown file
I want the viewer to answer keys at once after it opens
so that finding the file's links never freezes it.

## Refinement

* **Found 2026-12-12** by search-keystroke-cost: the first catch-up
  after opening a 50 000-line (3.5 MiB) markdown document takes about
  3.9 s in a debug build, inside `crate::implicit::refresh`
  (`crates/codeless-tui/src/implicit.rs`), which asks `doc.links`. It
  happens once per document and revision, on the main loop. Release
  was not measured. The hard rule: no command blocks the main loop
  for longer than a frame; long work is a job.
* **Read first:** measure debug and release; name where the time goes
  (`doc.links` itself, or what `refresh` does with its answer). If the
  fix makes `doc.links` (or its use here) a job, or changes what it
  returns, stop and report: a behaviour or contract change for the
  orchestrator. If it touches the main loop, report first (split
  roles then).
* **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] A budget test: after opening a 50 000-line markdown document,
      the first turn that refreshes its links stays within the
      repository's budget for the build it runs in (as in
      `crates/codeless-tui/tests/search_keystroke_budget.rs`); red
      before the fix.
- [ ] What took the time, and what was changed, is in "As built", with
      numbers before and after (debug and release).

## Execution notes

* **Files:** `crates/codeless-tui/src/implicit.rs`, the `doc.links`
  command in `crates/codeless-core`; tests beside
  `crates/codeless-tui/tests/search_keystroke_budget.rs`.
* **Depends on:** search-keystroke-cost.
