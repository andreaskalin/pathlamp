# A key typed into `/` on a large document answers within a frame

As a reader searching a large file
I want each key I type into `/` to show its matches at once
so that searching a long log never stalls the viewer.

## Refinement

* **Found 2026-12-11** by paste-search-budget: in a debug build, any
  key typed into the `/` prompt on a 50 000-line (3.5 MB) document
  takes about 1.3 s, whether the pattern is one character or 64 KiB;
  3 s and more under load. On 5 000 lines a 2 KiB paste took 325 ms,
  a 64 KiB one 540-564 ms. The match itself is not the cost: scanning
  3.5 MB took 40-80 ms. The rest is somewhere else in the keystroke's
  path (`search.update`'s result, highlights, the cursor move, the
  redraw).
* **Read first:** measure a release build too (the hard rule is a
  frame on the machine a reader uses, not a debug build); profile the
  path of one key in `/` on a 50 000-line file and name where the time
  goes before changing anything. If the fix is a job for the search
  (the hard rule's "long work is a job") or a change in what
  `search.update` returns, stop and report: that is a behaviour or
  contract change for the orchestrator.
* **Split roles:** none unless the fix touches the main loop (then
  report first). **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] A budget test: one key into `/` on a 50 000-line document stays
      within the repository's frame budget for the build it runs in
      (red before the fix).
- [ ] What took the time, and what was changed, is in "As built", with
      numbers before and after (debug and release).

## Execution notes

* **Files:** `crates/codeless-core/src/commands/search*`, the tui's
  search sync and drawing (`crates/codeless-tui/src/search.rs`,
  `search_marks.rs`); tests beside `crates/codeless-tui/tests/paste_search_budget.rs`.
* **Depends on:** paste-search-budget.
