# Fuzzy option for list filters

As a keyboard user
I want the generic list filter to accept a fuzzy mode
so that filtering a directory or table-of-contents pane works the same way file-finding does.

## Refinement

* The navigation track's generic list filter (`nav/milestone-3`,
  `filter-and-find` — used by `dir.filter` and the table-of-contents
  pane) gains a `mode = substring | fuzzy` parameter.
* The fuzzy branch is composed in the `dir.filter` command handler in
  `codeless-core`, calling `codeless-nav`'s existing list model for
  substring mode and `codeless-search`'s `fuzzy_match` for fuzzy mode
  — not inside `codeless-nav` itself, since its allowed dependencies
  (`model`, `fs`) do not include `codeless-search`.
* `dir.filter text=... mode=fuzzy` ranks and narrows entries by fuzzy
  score instead of a case-insensitive substring test.
* Fuzzy-mode entries carry `positions` for highlighting, matching
  `file-finder` and `heading-finder`.
* Clearing a fuzzy filter restores the full list and cursor exactly as
  it does for substring mode; this story does not change that
  contract.
* `mode` defaults to `substring`, so callers that omit it see no
  behaviour change from before this story.

## Acceptance criteria

- [ ] `dir.filter text=arc mode=fuzzy` on a directory containing
      `architecture.md` includes it for a non-contiguous query (for
      example `ac`).
- [ ] `dir.filter text=... mode=substring`, and `dir.filter` with
      `mode` omitted, behave exactly as before this story (regression
      test against `nav/milestone-3`'s existing filter tests).
- [ ] Fuzzy-mode results carry `positions`, read back from each
      entry's text, matching the query in order.
- [ ] Clearing a fuzzy filter restores the original list and cursor
      position.
- [ ] `codeless ctl dir.filter text=... mode=fuzzy` (dispatcher / CLI
      level) returns the narrowed, ranked list.

## Execution notes

* **Crates:** codeless-nav (`dir.filter`'s existing home), codeless-
  search (`fuzzy_match`, composed in codeless-core)
* **Commands:** `dir.filter` (extended with `mode`; no new command)
* **Depends on:** fuzzy-matcher, nav/milestone-3
* **Model:** sonnet
