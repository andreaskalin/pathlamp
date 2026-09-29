# Finding files

As a keyboard user
I want to find a file by typing a few characters of its name
so that I can jump to it without navigating the directory tree.

## Refinement

* `search.files pattern=arch` — new, owned by this track — runs
  incrementally over the walked file list, scored by `fuzzy-matcher`.
* "Incrementally" means retyping a character does not re-walk the
  tree: the first call for a given scope walks and caches the file
  list; later calls with a changed `pattern` but the same scope reuse
  the cached list, mirroring `search.update`'s pattern from
  milestone 1 but scoped to file names, not document content.
* Scope parameters reuse the `scopes` story's set (`subtree`, `types`,
  `text`, `visited`); the default scope is `text`, the same default
  walked list as project search.
* Results: a ranked list of `{path, score, positions}`, capped with a
  notice when the candidate count exceeds the cap (reusing milestone
  2's default).
* Out of scope: reacting to file-system change events to refresh the
  cache; a caller re-issues `search.files` to refresh it.

## Acceptance criteria

- [ ] `search.files pattern=arch` on the project fixture returns
      `docs/architecture.md` ranked first, matching the milestone
      demo.
- [ ] A second `search.files` call with the same scope and a changed
      `pattern` reuses the cached file list rather than re-walking
      (verified with a call counter on the walker in a test double).
- [ ] Each result carries `positions` that, read back from its `path`,
      spell out the query in order.
- [ ] A `scope=subtree path=docs` call excludes files outside `docs/`.
- [ ] `codeless ctl search.files pattern=arch` (dispatcher / CLI
      level) returns the ranked list as JSON.
- [ ] A fixture tree with more candidates than the cap truncates the
      result with a notice, reusing milestone 2's cap behaviour.

## Execution notes

* **Crates:** codeless-search, codeless-fs (walker reuse)
* **Commands:** `search.files` (new)
* **Depends on:** fuzzy-matcher, search/milestone-2
* **Model:** sonnet
