# Document model types

As an implementer of a later story
I want the `Document`, `Block`, `Span` and `Link` types with stable
ids and generated JSON schemas
so that every parser, command and later client shares one
serialisable model instead of each inventing its own.

## Refinement

* Types follow `docs/architecture.md`'s Document model section:
  `Document { id, kind, path, revision, text: TextStore, blocks:
  [Block] }`; `Block { id, kind, source: Range, children | spans |
  rows }` with the kinds listed there (`heading(level)`, `paragraph`,
  `list`, `item`, `quote`, `alert`, `code`, `table`, `rule`, `image`,
  `html`, `footnote`, `line`); `Span { kind, source: Range, text,
  class?, link? }`; `Link { id, target, title, kind }`.
* Document kinds `markdown`, `source`, `text`, `table`, `directory`,
  `results` are declared as an enum now, even though this milestone's
  parser only produces `text`; later tracks extend the enum's
  *handling*, not its *shape*.
* Ids are index paths (`b3.1.2` for a block, `l17` for a link),
  computed from each node's position in the tree, so they are
  reproducible without a counter or random generator.
* Every `Block` and `Span` carries its `source: Range` into the
  owning `Document`'s `TextStore`, which is what makes precise
  hit-testing and search highlighting possible later.
* Serde `Serialize`/`Deserialize` plus a `schemars` `JsonSchema`
  derive on every type, so `rpc.discover` can generate parameter and
  result schemas without hand-written JSON Schema.
* Styling is by class name only (`heading.1`, `code.inline`); no
  colour or style value appears anywhere in this crate, per
  "colours exist only in themes".
* `codeless-model` does no I/O and depends only on `codeless-text`,
  per the crate dependency table; never on `codeless-command`.
* Property test: for documents built from the fixture corpus, all ids
  are unique within a document and identical across two parses of the
  same input.

## Acceptance criteria

- [ ] `Document`, `Block`, `Span` and `Link` round-trip through
      `serde_json::to_value`/`from_value` without loss, for one
      hand-built example of each block kind.
- [ ] `schemars::schema_for!(Document)` produces a schema with
      `blocks` as an array property, checked by inspecting its shape.
- [ ] A block's id is a dotted index path reflecting its position
      (the second child of the third top-level block is `b3.2`, using
      the project's chosen indexing convention consistently).
- [ ] Two `Link`s in the same document never share an id, checked on
      a fixture with at least five links.
- [ ] Property test: for documents built from the fixture corpus,
      block and link ids are unique within a document, and identical
      across two independent constructions of the same input.

## Execution notes

* **Crates:** codeless-model.
* **Commands:** none.
* **Depends on:** text-store.
* **Model:** sonnet.
