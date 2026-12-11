# A long paste into a search prompt keeps the viewer responsive

As a reader who pastes a long text into `/` or a finder
I want the viewer to stay responsive
so that a paste never freezes the screen.

## Refinement

* **Found 2026-12-11** by the review of paste-into-prompt: a paste
  puts up to 64 KiB into the prompt in one event. In `/` that runs
  `search.update` with a 64 KiB pattern over the whole document on the
  main loop; in `g f` and the headings finder, `search.files` or
  `search.headings` with a 64 KiB fuzzy query. Before paste-into-prompt
  such a line could only come through `ctl`. Only the `:` prompt's
  insert has a budget test (`crates/codeless-tui/tests/prompt_insert_budget.rs`).
* **Read first, then choose:** measure a 64 KiB pattern in `/` on a
  large document and a 64 KiB query in `g f` on a repository (debug
  build). If either is over a frame: a lower length for the
  incremental search (a longer line is searched on Enter only, and the
  status line says so), or the search as a job. A behaviour or
  contract change goes to the orchestrator first.
* **Split roles:** none (no sanitising, no loop change expected).
  **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A budget test for a 64 KiB paste into `/` on a large document
      and into `g f` on a fixture repository: each stays within the
      repository's frame budget for a debug build (red before the fix
      if it does not).
- [ ] What a reader sees for a pattern too long to search as typed is
      documented in `docs/configuration.md`, if the fix adds such a
      limit.

## Execution notes

* **Files:** `crates/codeless-core/src/commands/search*`, the tui's
  prompt sync (`crates/codeless-tui/src/search.rs`); tests in
  `crates/codeless-tui/tests/`.
* **Depends on:** paste-into-prompt.
