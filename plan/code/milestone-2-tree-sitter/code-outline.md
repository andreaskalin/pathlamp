# Outline of source files

As a reader
I want the functions, methods, classes and other definitions in a
source file listed as an outline
so that the same table-of-contents pane that works for markdown
headings works for code, letting me jump straight to a definition.

## Refinement

* New command `sym.outline`, in the `sym` namespace reserved by the
  contracts, layer 1 (`docs/command-api.md`, Layers: "pure queries on
  files and documents"). Takes a `path`, parses it with the matching
  grammar from `grammar-set`, and returns the `@definition.*` captures
  from `tags.scm` as a flat, ordered list of `{ name, kind, location }`
  entries — the shape `doc.outline`'s `headings` array already uses
  for markdown, so callers do not branch on document kind.
* `sym.outline` is registered as the outline provider for document
  kind `source`, so the existing `doc.outline` command dispatches to
  it for source files exactly as it already does to markdown headings.
  `doc.outline` itself, owned by the core track, is otherwise
  unchanged; only the per-kind wiring point it already exposes is
  used.
* `kind` in each entry is the `tags.scm` definition kind (function,
  method, class, interface, module, …), not a codeless-specific
  taxonomy, so it stays stable across languages with no translation
  table to maintain.
* Nesting: `tags.scm` captures are flat by construction (no parent
  pointer), so the outline is a flat list ordered by source position,
  the way a file with many same-level headings is already a flat
  table of contents. Building a hierarchy is out of scope.
* A file whose language has no confirmed grammar (outside the set from
  `grammar-set`) returns an empty outline, not an error — Tier 0 still
  applies, the reader can still read the file, just without symbols.

## Acceptance criteria

- [ ] `codeless run doc.outline path=src/main.rs` on a Rust fixture
      with three top-level functions and one struct returns four
      entries, in source order, with correct `line` positions.
- [ ] Each returned entry's `location` round-trips: opening the file
      at that location lands on the definition's name, not the start
      of the enclosing block.
- [ ] A Python fixture with a class containing two methods returns the
      class and both methods as separate flat entries.
- [ ] A fixture in a language outside the confirmed grammar set
      returns an empty outline with no error.
- [ ] `sym.outline` invoked directly (`codeless run sym.outline
      path=src/main.rs`) returns the identical entries `doc.outline`
      returns for the same file, proving the two are the same data.

## Execution notes

* **Crates:** codeless-index, codeless-core.
* **Commands:** sym.outline (new); doc.outline (existing, wired to
  dispatch to it for kind `source`).
* **Depends on:** grammar-set.
* **Model:** sonnet.
