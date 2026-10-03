# Breadcrumbs

As a reader
I want to see the path from the project root and the heading trail at
my current position
so that I know where I am without scrolling up.

## Refinement

* `nav.breadcrumbs {}` takes no parameters: the position is the
  session's cursor (P1), as last reported by `nav.update`. It returns `{ segments: [{name, path}],
  heading_trail: [{level, text, slug}] }`.
* `segments` runs from the project root (the same definition
  established by `fs.resolve` in milestone 2) down to the currently
  open document or directory, one segment per path component.
* `heading_trail` is the chain of enclosing headings at the current
  cursor position — outermost first — read from the open document's
  block tree (in core, from `codeless_markdown::outline`;
  `codeless-nav` does not depend on `codeless-markdown`; a source
  document has no headings). It is empty for a directory document, or for a position
  above the first heading in a document that has one.
* This command works for both ordinary documents and `directory`
  documents, per the design stance that directories are documents:
  `segments` is meaningful for both; `heading_trail` is simply empty
  for a directory.

## Acceptance criteria

- [ ] `nav.breadcrumbs` on a document three directories below the
      project root returns four path segments (the root plus three).
- [ ] After `nav.update line=N` with `N` under an `h2` nested inside
      an `h1`, `nav.breadcrumbs` returns a `heading_trail` of length 2, outer heading
      first.
- [ ] `nav.breadcrumbs` on an open `directory` document returns path
      segments and an empty `heading_trail`.
- [ ] `codeless ctl nav.breadcrumbs` exercises the command through
      the dispatcher, matching the milestone demo.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** nav.breadcrumbs.
* **Depends on:** directory-document, nav/milestone-2 (resolve, for
  the project root).
* **Model:** sonnet. Re-estimated 2 → 3: a trail from the outline at a
  reported position, for two document kinds.
