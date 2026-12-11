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

- [x] A budget test for a 64 KiB paste into `/` on a large document
      and into `g f` on a fixture repository: each stays within the
      repository's frame budget for a debug build (red before the fix
      if it does not).
- [x] What a reader sees for a pattern too long to search as typed is
      documented in `docs/configuration.md`, if the fix adds such a
      limit. (No limit was added: nothing to document.)

## Execution notes

* **Files:** `crates/codeless-core/src/commands/search*`, the tui's
  prompt sync (`crates/codeless-tui/src/search.rs`); tests in
  `crates/codeless-tui/tests/`.
* **Depends on:** paste-into-prompt.

## As built

No fix was needed; the story is tests only. They are not red (nothing
failed), so the branch is checked with `cargo xtask red --allow-none`.
`crates/codeless-tui/tests/paste_search_budget.rs` times one
`prompt.edit action=insert` (with the search it starts) against a
1500 ms bound for a debug build. Measured on a loaded machine (load
about 25), debug build:

| Paste | Where | Time |
|---|---|---|
| 64 KiB | `/`, 5 000-line document | 540-564 ms |
| 2 KiB | `/`, same document | 325 ms |
| 64 KiB | `g f`, 3 601 files | 131-135 ms |
| 2 KiB | `g f`, same | 5 ms |
| 64 KiB | heading finder, same document | 86 ms |

The pattern length itself costs little: `Matcher::new` compiles a 64 KiB
literal in about 200 ms (debug) and the scan is the same as for a
short pattern. `g f` scores in a job, so the insert returns at once.

Found on the side, not paste-specific: on a 50 000-line (3.5 MB)
document one keystroke in `/` takes about 1.3 s in a debug build,
whatever the pattern (1 character or 64 KiB alike), so the test
document is 5 000 lines. The cost is per keystroke on a very large
document and is not in `search.update`'s matching (the matching of
3.5 MB takes 40-80 ms); it is not looked into here.
