# Tree view model

As a reader
I want to expand a subdirectory in place without leaving the current
listing
so that I can see more of the tree without losing context.

## Refinement

* `dir.expand { path? }` expands the entry at `path`, or the entry
  under the cursor when `path` is omitted, within the currently open
  `directory` document: it fetches that entry's children with
  `fs.list` and inserts them as nested `line` blocks under the entry's
  block, using the block tree's `children` (`docs/architecture.md`'s
  document model). The synthetic text of `directory-document` is
  extended with the children's lines, indented, and ranges are
  recomputed. The cursor stays on the expanded entry.
* `dir.collapse { path? }` removes an expanded entry's nested blocks,
  leaving the entry itself as a single line again; `path` defaults to
  the entry under the cursor, the same as `dir.expand`.
* Expansion is lazy: children are fetched only when `dir.expand` is
  called for that specific directory, never eagerly for the whole
  tree, per the milestone's design note.
* Expansion state (the set of expanded paths) is kept for the open
  directory document, so it can be reapplied if the document is
  reopened or refreshed.
* `dir.open` itself is unaffected by this story: a directory document
  starts flat, and becomes a tree only through `dir.expand` calls —
  "both are views of the same listing data" with no separate mode to
  switch.
* With a filter active (`filter-and-find`), expanded children are
  filtered by the same text; an expanded directory with no matching
  children stays visible.
* An entry that no longer exists when `dir.expand` is called (removed
  after the document was opened) is marked with an error, matching
  `listing`'s "errors as entries" rule, rather than failing the whole
  call.

## Acceptance criteria

- [x] `dir.expand path=docs` inserts one nested block per entry of
      `docs`, under the `docs` entry's block.
- [x] `dir.collapse path=docs` removes those nested blocks, leaving
      the single `docs` entry.
- [x] Expanding one directory does not fetch the contents of any
      sibling directory: a sibling remains unexpanded with no
      children present.
- [x] Expanding two directories, collapsing one, then re-expanding it
      restores its children without disturbing the other's expansion
      state.
- [x] Expanding a directory removed from disk after the document was
      opened marks that entry with an error instead of failing
      `dir.expand`.
- [x] `dir.expand` called with no `path` expands the entry currently
      under the cursor; `dir.collapse` called with no `path` collapses
      it the same way.

## Execution notes

* **Crates:** codeless-nav, codeless-fs, codeless-core.
* **Commands:** dir.expand, dir.collapse.
* **Depends on:** directory-document.
* **Model:** sonnet.
