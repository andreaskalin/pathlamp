# Inline spans

As an implementer of a later story
I want inline markdown — text, emphasis, strong, strike, inline
code, and hard and soft breaks — turned into nested, source-ranged
spans
so that layout can render styled runs and later stories can map
screen cells back to exact source text.

## Refinement

* Map comrak's inline nodes to model `Span` kinds: `text`,
  `emphasis`, `strong`, `strike`, `code`, `break`. Link and image
  spans are explicitly out of scope here and belong entirely to the
  `links` story.
* `emphasis`, `strong` and `strike` are container spans: nested
  markup (`**bold *and italic***`) produces a span whose children
  are further spans, so styles compose correctly.
* Inline `code` spans store their literal text unprocessed — no
  further inline parsing happens inside backticks, so
  `` `a * b` `` never produces an emphasis span.
* A hard break (trailing double space, or a backslash before the
  newline) and a soft break (a single newline) both produce `break`
  spans; their source ranges differ (the hard break's range includes
  the trailing spaces or backslash), which is how layout tells them
  apart later.
* Every span's source range, read back from the input, equals that
  span's own source text, including its markdown syntax (asterisks,
  backticks) — the same verification rule as for blocks.
* Property test: concatenating the text of all spans of a paragraph,
  in order, reproduces the paragraph's plain text.

## Acceptance criteria

- [x] A fixture with emphasis, strong, strikethrough and inline code
      parses into correctly typed and, where applicable, nested
      spans.
- [x] Property test: concatenating the text of all spans of a
      paragraph gives the paragraph's plain text, for a corpus of at
      least twenty paragraph fixtures.
- [x] Every span's source range, read back from the input, matches
      the span's own source text for a corpus including nested
      emphasis.
- [x] Inline code spans preserve literal text unprocessed: a code
      span containing `*` produces no nested emphasis span.
- [x] A fixture with both a hard break and a soft break parses to two
      `break` spans whose source ranges match the raw break syntax
      (backslash-plus-newline for hard, single newline for soft).
- [x] `**bold *and italic***` parses as a `strong` span containing a
      nested `emphasis` child span.

## Execution notes

* **Crates:** codeless-markdown, codeless-model.
* **Commands:** none.
* **Depends on:** blocks.
* **Model:** sonnet.
