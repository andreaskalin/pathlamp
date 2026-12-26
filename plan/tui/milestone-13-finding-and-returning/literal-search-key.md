# A key for searching the text as typed

As a reader of code
I want a search for `foo(` that needs no backslash
so that I can search for what I see.

## Refinement

From the backlog, as it stood 2026-12-26:

* **A search for the text as typed, with a key of its own.** Andreas
  (2026-12-24, P110): `/` and `?` take a regular expression, as in `less`
  and vim; a literal search, for `foo(` without a backslash, gets another
  key. `search.start mode=plain` has it already; needed are a `mode` preset
  for `prompt.open kind=search` (a contract row), a prompt that says which
  it is, and an unmodified key in each profile. `less` changes the mode
  within the prompt with `ctrl-r`. Waits until 0.2 and 0.3 are done.

## Acceptance criteria

- [ ] A key without modifiers in each profile opens a prompt that searches
      the text as typed.
- [ ] The prompt says which kind of search it is.
- [ ] `n`, `N` and an empty line repeat the search in the same mode.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-keymap, pathlamp-tui.
* **Depends on:** nothing; a contract row for `prompt.open`, by the orchestrator.
* **Split roles** (P100).
* **Model:** sonnet.
