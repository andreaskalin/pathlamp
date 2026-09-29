# Block structure

As an implementer of a later story
I want comrak's AST turned into typed, source-ranged blocks —
heading, paragraph, list, item, quote, code, rule and html
so that every later story can walk a real block tree instead of
reaching into comrak's own AST.

## Refinement

* Enable comrak's GFM extension set at parse time (tables,
  strikethrough, task lists, footnotes, autolinks); this story only
  covers block *structure* — tables, task markers, alerts and
  footnote definitions get their own model detail in `gfm-extras`.
* Map each comrak AST node kind to one model `Block` kind:
  `heading(level)`, `paragraph`, `list(ordered, start, tight)`,
  `item(task?)`, `quote`, `code(lang, fence)`, `rule`, `html`.
* Every block gets an id as an index path (`b3.1.2`), so ids are
  reproducible across identical parses, per the document model in
  `docs/architecture.md`.
* Convert comrak's `sourcepos` (1-based line/col) to the model's
  `Range`/`Pos` (`{ offset, line, col }`), with `offset` as the
  canonical byte position; the conversion depends on
  `codeless-text`'s line index.
* Pin comrak to the newest release available at implementation time
  (0.55.0 as of the research pass), not the 0.31 markless pins.
* An `html` block stores its literal source text and is never
  interpreted or expanded — it is shown as text at render time.
* Out of scope: inline spans (`inlines`), table/task-list/alert/
  footnote-definition detail (`gfm-extras`), and link resolution
  (`links`).

## Acceptance criteria

- [ ] Parsing a fixture covering every block kind returns blocks
      with the correct kind and nesting for heading, paragraph,
      list/item, quote, code, rule and html.
- [ ] Each block's source range, read back from the input file,
      equals exactly that block's own source text, across the fixture
      corpus.
- [ ] Block ids are unique within a parse and identical across two
      parses of the same input.
- [ ] A corpus of hostile and malformed fixtures (deep nesting, an
      empty file, invalid UTF-8, a very long single line) parses
      without panicking.
- [ ] An HTML block's `kind` is `html` and its stored text equals the
      raw HTML from the source, not an interpreted form.
- [ ] A fenced code block records both its language (from the fence
      info string) and its fence style (backtick or tilde).

## Execution notes

* **Crates:** codeless-markdown, codeless-model, codeless-text.
* **Commands:** none.
* **Depends on:** core/milestone-1.
* **Model:** sonnet.
