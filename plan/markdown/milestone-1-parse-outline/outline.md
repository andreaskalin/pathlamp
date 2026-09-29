# Outline

As a reader
I want a document's headings turned into a slugged, leveled outline
so that I can see a document's structure and jump straight to a
section, the way I would on GitHub.

## Refinement

* Build a flat, document-order list of headings from `heading`
  blocks, each carrying its `level` — the level alone encodes
  nesting, so no separate tree structure is needed for the model.
* Slugs follow GitHub's algorithm: lowercase the heading text, strip
  characters that are not alphanumeric, hyphen, underscore or space,
  replace spaces with hyphens, and append `-1`, `-2`, … to duplicate
  slugs in document order.
* `doc.outline` (layer 1 primitive) returns
  `{headings: [{level, slug, text, location}]}`, matching the
  milestone demo's `jq` usage against `.headings[]`.
* Each heading's `location` carries the heading block's `pos`
  (offset, line, col), so a jump lands precisely on the heading, not
  an approximate line.
* Out of scope: a toc pane, `nav.jump` or any widget — those belong
  to the nav and tui tracks, which consume `doc.outline`.

## Acceptance criteria

- [x] `codeless run doc.outline path=FILE` returns headings in
      document order with the correct `level` for each.
- [x] Two headings with identical text produce slugs `foo` and
      `foo-1`, in order of appearance.
- [x] A heading slug for a plain-ASCII heading matches GitHub's own
      slug for the same text, spot-checked against a fixture set.
- [x] Each heading's `location.pos` points at the heading's own
      source offset, not an approximation.

## Execution notes

* **Crates:** codeless-markdown, codeless-model, codeless-core.
* **Commands:** doc.outline (new).
* **Depends on:** blocks.
* **Model:** sonnet.
